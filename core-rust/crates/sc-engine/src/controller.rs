use std::sync::{Arc, Mutex};
use std::time::Duration;

use sc_protocol::{Body, Command, DeviceInfo, Envelope, TvEvent};
use sc_session::{
    controller_handshake, spawn_link, Backoff, ConnectionState, DisconnectReason, HandshakeError,
    LinkConfig, LinkParts, SeqCounter, Timing,
};
use sc_transport::{connect, split};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

/// Receives everything the controller learns. Called from engine threads: return quickly.
pub trait ControllerListener: Send + Sync + 'static {
    fn on_connection_state(&self, state: ConnectionState);
    fn on_event(&self, event: TvEvent);
}

/// Phone side of the connection.
///
/// Cheap handle: every method only queues a request for the supervisor task and returns.
/// Dropping the last handle stops the supervisor and closes the connection.
pub struct Controller {
    control: mpsc::Sender<Control>,
    state: Arc<Mutex<ConnectionState>>,
}

impl Controller {
    pub fn new(
        rt: &Handle,
        device: DeviceInfo,
        listener: Arc<dyn ControllerListener>,
        timing: Timing,
    ) -> Self {
        let (control, control_rx) = mpsc::channel(64);
        let state = Arc::new(Mutex::new(ConnectionState::initial()));
        let supervisor = Supervisor {
            rt: rt.clone(),
            device,
            listener,
            timing,
            state: state.clone(),
            control: control_rx,
        };
        rt.spawn(supervisor.run());
        Self { control, state }
    }

    /// Connect to a TV. Replaces any current connection.
    pub fn connect(&self, host: impl Into<String>, port: u16) {
        let _ = self.control.try_send(Control::Connect {
            host: host.into(),
            port,
        });
    }

    /// Disconnect and stop reconnecting.
    pub fn disconnect(&self) {
        let _ = self.control.try_send(Control::Disconnect);
    }

    /// The device's network changed: retry immediately instead of waiting out the backoff.
    pub fn network_changed(&self) {
        let _ = self.control.try_send(Control::NetworkChanged);
    }

    /// Send a command. Dropped silently when not connected.
    pub fn send(&self, command: Command, ack: bool) {
        let _ = self.control.try_send(Control::Send { command, ack });
    }

    pub fn state(&self) -> ConnectionState {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

enum Control {
    Connect { host: String, port: u16 },
    Disconnect,
    NetworkChanged,
    Send { command: Command, ack: bool },
}

#[derive(Clone)]
struct Target {
    host: String,
    port: u16,
}

enum SessionEnd {
    Disconnected(DisconnectReason),
    Switch(Target),
    Shutdown,
}

enum Attempt {
    Linked(LinkParts),
    Fatal(DisconnectReason),
    Transient,
    End(SessionEnd),
}

enum Wait {
    Elapsed,
    NetworkChanged,
    End(SessionEnd),
}

enum AttemptError {
    Fatal(DisconnectReason),
    Transient,
}

struct Supervisor {
    rt: Handle,
    device: DeviceInfo,
    listener: Arc<dyn ControllerListener>,
    timing: Timing,
    state: Arc<Mutex<ConnectionState>>,
    control: mpsc::Receiver<Control>,
}

impl Supervisor {
    async fn run(mut self) {
        let mut next: Option<Target> = None;
        loop {
            let target = match next.take() {
                Some(target) => target,
                None => match self.wait_for_connect().await {
                    Some(target) => target,
                    None => return,
                },
            };
            match self.session(target).await {
                SessionEnd::Disconnected(reason) => {
                    self.set_state(ConnectionState::Disconnected(reason))
                }
                SessionEnd::Switch(target) => next = Some(target),
                SessionEnd::Shutdown => return,
            }
        }
    }

    fn set_state(&self, new: ConnectionState) {
        {
            let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if *guard == new {
                return;
            }
            *guard = new.clone();
        }
        self.listener.on_connection_state(new);
    }

    /// Idle until the user asks to connect. `None` means every handle is gone.
    async fn wait_for_connect(&mut self) -> Option<Target> {
        loop {
            match self.control.recv().await? {
                Control::Connect { host, port } => return Some(Target { host, port }),
                Control::Disconnect | Control::NetworkChanged | Control::Send { .. } => {}
            }
        }
    }

    /// One user-requested connection, including all automatic reconnects.
    async fn session(&mut self, target: Target) -> SessionEnd {
        let mut backoff = Backoff::new(self.timing.backoff_base, self.timing.backoff_max);
        self.set_state(ConnectionState::Connecting);

        loop {
            match self.attempt(&target).await {
                Attempt::Linked(parts) => {
                    backoff.reset();
                    self.set_state(ConnectionState::Connected);
                    if let Some(end) = self.run_connected(parts).await {
                        return end;
                    }
                    // Link lost: fall through and reconnect.
                }
                Attempt::Fatal(reason) => return SessionEnd::Disconnected(reason),
                Attempt::Transient => {}
                Attempt::End(end) => return end,
            }

            let delay = backoff.next_delay();
            self.set_state(ConnectionState::Reconnecting {
                attempt: backoff.attempt(),
                next_in: delay,
            });
            match self.wait_before_retry(delay).await {
                Wait::Elapsed => {}
                Wait::NetworkChanged => backoff.reset(),
                Wait::End(end) => return end,
            }
        }
    }

    /// Open the connection and shake hands, while still listening for user requests.
    async fn attempt(&mut self, target: &Target) -> Attempt {
        let work = connect_and_handshake(
            self.rt.clone(),
            target.clone(),
            self.device.clone(),
            self.timing,
        );
        tokio::pin!(work);
        loop {
            tokio::select! {
                result = &mut work => {
                    return match result {
                        Ok(parts) => Attempt::Linked(parts),
                        Err(AttemptError::Fatal(reason)) => Attempt::Fatal(reason),
                        Err(AttemptError::Transient) => Attempt::Transient,
                    };
                }
                request = self.control.recv() => match request {
                    None => return Attempt::End(SessionEnd::Shutdown),
                    Some(Control::Disconnect) => {
                        return Attempt::End(SessionEnd::Disconnected(DisconnectReason::UserRequested));
                    }
                    Some(Control::Connect { host, port }) => {
                        return Attempt::End(SessionEnd::Switch(Target { host, port }));
                    }
                    Some(Control::NetworkChanged) | Some(Control::Send { .. }) => {}
                },
            }
        }
    }

    /// Sleep before the next attempt, but react to the user and to network changes.
    async fn wait_before_retry(&mut self, delay: Duration) -> Wait {
        let sleep = tokio::time::sleep(delay);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                _ = &mut sleep => return Wait::Elapsed,
                request = self.control.recv() => match request {
                    None => return Wait::End(SessionEnd::Shutdown),
                    Some(Control::Disconnect) => {
                        return Wait::End(SessionEnd::Disconnected(DisconnectReason::UserRequested));
                    }
                    Some(Control::Connect { host, port }) => {
                        return Wait::End(SessionEnd::Switch(Target { host, port }));
                    }
                    Some(Control::NetworkChanged) => return Wait::NetworkChanged,
                    Some(Control::Send { .. }) => {}
                },
            }
        }
    }

    /// Run while connected. `None` = the link was lost (reconnect); `Some` = stop for good.
    async fn run_connected(&mut self, parts: LinkParts) -> Option<SessionEnd> {
        let LinkParts {
            handle,
            mut incoming,
            mut done,
        } = parts;

        let end: Option<SessionEnd> = loop {
            tokio::select! {
                message = incoming.recv() => match message {
                    Some(envelope) => self.dispatch(envelope),
                    // The link task ended; collect its result below.
                    None => break None,
                },
                request = self.control.recv() => match request {
                    None => break Some(SessionEnd::Shutdown),
                    Some(Control::Disconnect) => {
                        break Some(SessionEnd::Disconnected(DisconnectReason::UserRequested));
                    }
                    Some(Control::Connect { host, port }) => {
                        break Some(SessionEnd::Switch(Target { host, port }));
                    }
                    Some(Control::NetworkChanged) => {}
                    Some(Control::Send { command, ack }) => {
                        let _ = handle.try_send(Body::Command(command), None, ack);
                    }
                },
                _exit = &mut done => break None,
            }
        };

        if end.is_some() {
            // We are the one ending it: say goodbye and give the link a moment to finish.
            handle.close(match &end {
                Some(SessionEnd::Switch(_)) => "switching_tv",
                Some(SessionEnd::Shutdown) => "shutdown",
                _ => "user_disconnect",
            });
            let _ = tokio::time::timeout(Duration::from_secs(1), &mut done).await;
        } else {
            // Deliver anything that arrived just before the link ended.
            while let Ok(envelope) = incoming.try_recv() {
                self.dispatch(envelope);
            }
        }
        end
    }

    fn dispatch(&self, envelope: Envelope) {
        if let Body::Event(event) = envelope.body {
            self.listener.on_event(event);
        }
    }
}

async fn connect_and_handshake(
    rt: Handle,
    target: Target,
    device: DeviceInfo,
    timing: Timing,
) -> Result<LinkParts, AttemptError> {
    let stream = connect(&target.host, target.port, timing.connect_timeout)
        .await
        .map_err(|_| AttemptError::Transient)?;
    let (mut reader, mut writer) = split(stream);
    let seq = Arc::new(SeqCounter::new());

    match controller_handshake(&mut reader, &mut writer, &seq, &device, &timing).await {
        Ok(_agent) => Ok(spawn_link(
            &rt,
            reader,
            writer,
            seq,
            LinkConfig::controller(&timing),
        )),
        Err(HandshakeError::Rejected(reason)) => {
            Err(AttemptError::Fatal(DisconnectReason::Rejected(reason)))
        }
        Err(HandshakeError::Protocol(message)) => {
            Err(AttemptError::Fatal(DisconnectReason::ProtocolError(message)))
        }
        Err(_) => Err(AttemptError::Transient),
    }
}
