use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sc_protocol::{
    AuthMode, Body, Capabilities, CommandStatus, DeviceInfo, Envelope, MediaState, RejectReason,
    TvEvent, TvState, VolumeState,
};
use sc_session::{
    read_hello, send_hello_ack, spawn_link, supports_version, LinkConfig, LinkHandle, LinkParts,
    SeqCounter, Timing,
};
use sc_transport::split;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;
use tokio::sync::watch;

/// Receives agent events. Called from engine threads: return quickly.
pub trait AgentListener: Send + Sync + 'static {
    fn on_controller_connected(&self, controller: DeviceInfo);
    fn on_controller_disconnected(&self);
}

/// TV side: accepts one controller at a time.
///
/// Dropping the agent (or calling [`stop`](Agent::stop)) closes the listening socket and
/// the active connection.
pub struct Agent {
    port: u16,
    shutdown: watch::Sender<bool>,
}

impl Agent {
    /// Bind `bind` and start accepting. Port 0 picks a free port; see [`port`](Agent::port).
    pub fn start(
        rt: &Handle,
        bind: SocketAddr,
        device: DeviceInfo,
        listener: Arc<dyn AgentListener>,
        timing: Timing,
    ) -> io::Result<Agent> {
        let std_listener = std::net::TcpListener::bind(bind)?;
        std_listener.set_nonblocking(true)?;
        let port = std_listener.local_addr()?.port();

        let (shutdown, shutdown_rx) = watch::channel(false);
        let shared = Arc::new(Shared {
            rt: rt.clone(),
            state: Mutex::new(initial_state(&device)),
            device,
            listener,
            timing,
            current: tokio::sync::Mutex::new(None),
            next_connection: AtomicU64::new(1),
        });
        rt.spawn(accept_loop(std_listener, shared, shutdown_rx));
        Ok(Agent { port, shutdown })
    }

    /// The port actually bound.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Stop listening and drop the active connection. Safe to call more than once.
    pub fn stop(&self) {
        let _ = self.shutdown.send(true);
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
        Body::Command(_) => {
            // Commands are implemented in a later step.
            let _ = handle
                .send(
                    Body::Event(TvEvent::CommandResult {
                        status: CommandStatus::Unsupported,
                    }),
                    Some(envelope.seq),
                    false,
                )
                .await;
        }
        _ => {}
    }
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
