use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sc_protocol::{
    AuthMode, Body, Capabilities, Command, CommandStatus, DeviceInfo, Envelope, MediaAction,
    MediaSession, MediaState, RejectReason, TvEvent, TvState, VolumeAction, VolumeState,
};
use sc_session::{
    read_hello, send_hello_ack, spawn_link, supports_version, LinkConfig, LinkHandle, LinkParts,
    SeqCounter, Timing,
};
use sc_transport::split;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};

/// Receives agent events. Called from engine threads: return quickly.
pub trait AgentListener: Send + Sync + 'static {
    fn on_controller_connected(&self, controller: DeviceInfo);
    fn on_controller_disconnected(&self);
}

/// Does the actual work on the TV (the platform side: Android in production).
///
/// Called on a blocking worker thread, so it may take a moment, but should not hang.
/// `session_id = None` means "the primary session".
pub trait PlatformHandler: Send + Sync + 'static {
    fn media_action(&self, session_id: Option<String>, action: MediaAction) -> CommandStatus;
    fn volume_action(&self, action: VolumeAction) -> CommandStatus;
}

/// TV side: accepts one controller at a time.
///
/// Dropping the agent (or calling [`stop`](Agent::stop)) closes the listening socket and
/// the active connection.
pub struct Agent {
    port: u16,
    shutdown: watch::Sender<bool>,
    shared: Arc<Shared>,
    events: mpsc::UnboundedSender<TvEvent>,
}

impl Agent {
    /// Bind `bind` and start accepting. Port 0 picks a free port; see [`port`](Agent::port).
    pub fn start(
        rt: &Handle,
        bind: SocketAddr,
        device: DeviceInfo,
        listener: Arc<dyn AgentListener>,
        handler: Arc<dyn PlatformHandler>,
        timing: Timing,
    ) -> io::Result<Agent> {
        let std_listener = std::net::TcpListener::bind(bind)?;
        std_listener.set_nonblocking(true)?;
        let port = std_listener.local_addr()?.port();

        let (shutdown, shutdown_rx) = watch::channel(false);
        let (events, events_rx) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            rt: rt.clone(),
            state: Mutex::new(initial_state(&device)),
            device,
            listener,
            handler,
            timing,
            current: tokio::sync::Mutex::new(None),
            next_connection: AtomicU64::new(1),
        });
        rt.spawn(accept_loop(std_listener, shared.clone(), shutdown_rx));
        rt.spawn(broadcast_loop(shared.clone(), events_rx));
        Ok(Agent {
            port,
            shutdown,
            shared,
            events,
        })
    }

    /// The port actually bound.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stop listening and drop the active connection. Safe to call more than once.
    pub fn stop(&self) {
        let _ = self.shutdown.send(true);
    }

    // ---- state published to the controller -------------------------------------------------

    /// Add or replace one media session.
    pub fn update_media_session(&self, session: MediaSession) {
        self.publish(TvEvent::MediaSessionUpdated {
            session: Box::new(session),
        });
    }

    pub fn remove_media_session(&self, session_id: &str) {
        self.publish(TvEvent::MediaSessionRemoved {
            session_id: session_id.to_string(),
        });
    }

    /// Choose which session the controller shows by default.
    pub fn set_primary_session(&self, session_id: Option<String>) {
        self.publish(TvEvent::PrimarySessionChanged { session_id });
    }

    /// Re-anchor a session's playback position (seek, pause/resume, periodic refresh).
    pub fn sync_position(&self, session_id: &str, position_ms: u64, speed: f32) {
        self.publish(TvEvent::PositionSync {
            session_id: session_id.to_string(),
            position_ms,
            speed,
        });
    }

    pub fn update_volume(&self, volume: VolumeState) {
        self.publish(TvEvent::VolumeChanged { volume });
    }

    pub fn update_capabilities(&self, capabilities: Capabilities) {
        self.publish(TvEvent::CapabilitiesChanged { capabilities });
    }

    /// Update our own snapshot and queue the event for the connected controller, in order.
    fn publish(&self, event: TvEvent) {
        let mut state = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        state.apply(&event);
        let _ = self.events.send(event);
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        self.stop();
    }
}

struct ActiveController {
    connection_id: u64,
    device_id: String,
    handle: LinkHandle,
}

struct Shared {
    rt: Handle,
    device: DeviceInfo,
    listener: Arc<dyn AgentListener>,
    handler: Arc<dyn PlatformHandler>,
    timing: Timing,
    state: Mutex<TvState>,
    current: tokio::sync::Mutex<Option<ActiveController>>,
    next_connection: AtomicU64,
}

fn initial_state(device: &DeviceInfo) -> TvState {
    TvState {
        device: device.clone(),
        capabilities: Capabilities::default(),
        media: MediaState::default(),
        volume: VolumeState {
            level: 0,
            max: 0,
            muted: false,
            fixed: true,
        },
        active_app: None,
        input_field: None,
    }
}

/// Forwards published events to whoever is connected right now, in the order they were published.
/// Ends when the `Agent` is dropped.
async fn broadcast_loop(shared: Arc<Shared>, mut events: mpsc::UnboundedReceiver<TvEvent>) {
    while let Some(event) = events.recv().await {
        let current = shared.current.lock().await;
        if let Some(active) = current.as_ref() {
            // A congested queue drops the event: the next snapshot or position sync catches up.
            let _ = active.handle.try_send(Body::Event(event), None, false);
        }
    }
}

async fn accept_loop(
    std_listener: std::net::TcpListener,
    shared: Arc<Shared>,
    mut shutdown: watch::Receiver<bool>,
) {
    let listener = match TcpListener::from_std(std_listener) {
        Ok(listener) => listener,
        Err(_) => return,
    };
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _peer)) => {
                    tokio::spawn(handle_connection(stream, shared.clone(), shutdown.clone()));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            },
        }
    }
}

async fn handle_connection(
    stream: TcpStream,
    shared: Arc<Shared>,
    mut shutdown: watch::Receiver<bool>,
) {
    let _ = stream.set_nodelay(true);
    let (mut reader, mut writer) = split(stream);
    let seq = Arc::new(SeqCounter::new());

    let (hello, hello_seq) = match read_hello(&mut reader, &shared.timing).await {
        Ok(hello) => hello,
        Err(_) => return,
    };

    if !supports_version(&hello) {
        let _ = send_hello_ack(
            &mut writer,
            &seq,
            hello_seq,
            &shared.device,
            false,
            AuthMode::Rejected {
                reason: RejectReason::VersionMismatch,
            },
            &shared.timing,
        )
        .await;
        return;
    }

    let connection_id = shared.next_connection.fetch_add(1, Ordering::Relaxed);
    let controller = hello.device;

    // Admission control. Held across the reply so two simultaneous hellos cannot both win.
    let mut current = shared.current.lock().await;
    if let Some(active) = current.as_ref() {
        if active.device_id != controller.device_id {
            let _ = send_hello_ack(
                &mut writer,
                &seq,
                hello_seq,
                &shared.device,
                false,
                AuthMode::Rejected {
                    reason: RejectReason::Busy,
                },
                &shared.timing,
            )
            .await;
            return;
        }
        // Same phone coming back (for example after a Wi-Fi change): the old link is stale.
        active.handle.close("replaced");
    }

    if send_hello_ack(
        &mut writer,
        &seq,
        hello_seq,
        &shared.device,
        true,
        AuthMode::Open,
        &shared.timing,
    )
    .await
    .is_err()
    {
        return;
    }

    let LinkParts {
        handle,
        mut incoming,
        mut done,
    } = spawn_link(&shared.rt, reader, writer, seq, LinkConfig::agent(&shared.timing));
    *current = Some(ActiveController {
        connection_id,
        device_id: controller.device_id.clone(),
        handle: handle.clone(),
    });
    drop(current);

    shared.listener.on_controller_connected(controller);
    send_snapshot(&shared, &handle, Some(hello_seq)).await;

    loop {
        tokio::select! {
            message = incoming.recv() => match message {
                Some(envelope) => handle_message(&shared, &handle, envelope).await,
                None => break,
            },
            _ = &mut done => break,
            _ = shutdown.changed() => {
                handle.close("agent_stopping");
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut done).await;
                break;
            }
        }
    }

    let mut current = shared.current.lock().await;
    let still_current = current
        .as_ref()
        .map(|active| active.connection_id == connection_id)
        .unwrap_or(false);
    if still_current {
        *current = None;
        drop(current);
        shared.listener.on_controller_disconnected();
    }
}

async fn handle_message(shared: &Shared, handle: &LinkHandle, envelope: Envelope) {
    match envelope.body {
        Body::RequestSnapshot => send_snapshot(shared, handle, Some(envelope.seq)).await,
        Body::Command(command) => {
            let status = execute(shared, command).await;
            // Failures are always reported; success only when the controller asked for it.
            if envelope.ack || !matches!(status, CommandStatus::Ok) {
                let _ = handle
                    .send(
                        Body::Event(TvEvent::CommandResult { status }),
                        Some(envelope.seq),
                        false,
                    )
                    .await;
            }
        }
        _ => {}
    }
}

/// Run a command on a blocking worker so a slow platform call never stalls the connection.
async fn execute(shared: &Shared, command: Command) -> CommandStatus {
    let handler = shared.handler.clone();
    let result = match command {
        Command::Media { session_id, action } => {
            tokio::task::spawn_blocking(move || handler.media_action(session_id, action)).await
        }
        Command::Volume { action } => {
            tokio::task::spawn_blocking(move || handler.volume_action(action)).await
        }
        // Keys, text, app launch and system actions arrive in later steps.
        _ => return CommandStatus::Unsupported,
    };
    result.unwrap_or_else(|_| CommandStatus::Failed {
        message: "the TV app failed while running the command".to_string(),
    })
}

async fn send_snapshot(shared: &Shared, handle: &LinkHandle, re: Option<u64>) {
    let state = shared
        .state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let _ = handle
        .send(
            Body::Event(TvEvent::Snapshot {
                state: Box::new(state),
            }),
            re,
            false,
        )
        .await;
}
