//! UniFFI surface of the Smart Control engine.
//!
//! The types below are deliberately separate from `sc-protocol`: they are the shape Kotlin
//! sees (plain records and enums), so the wire protocol can evolve without touching the apps.
//!
//! Every exported method returns immediately. Results and state changes arrive through the
//! listener interfaces, on engine threads: Kotlin handlers must only publish into a
//! `StateFlow` and return.

uniffi::setup_scaffolding!();

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, OnceLock};

use sc_engine::{
    Agent as CoreAgent, AgentListener as CoreAgentListener, Controller as CoreController,
    ControllerListener as CoreControllerListener,
};
use sc_protocol::{Body, DeviceInfo, Envelope, Heartbeat, RejectReason, TvEvent, PROTOCOL_VERSION};
use sc_session::{ConnectionState as CoreState, DisconnectReason as CoreReason, Timing};

// ---------------------------------------------------------------- runtime

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// One small Tokio runtime shared by every controller and agent in the process.
fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("sc-engine")
            .enable_all()
            .build()
            .expect("failed to start the Smart Control runtime")
    })
}

// ------------------------------------------------------------ smoke tests

/// Human-readable engine version, e.g. `sc-ffi 0.2.0 (protocol v1)`.
#[uniffi::export]
pub fn engine_version() -> String {
    format!(
        "sc-ffi {} (protocol v{})",
        env!("CARGO_PKG_VERSION"),
        PROTOCOL_VERSION
    )
}

/// A real protocol message serialized with `sc-protocol`.
#[uniffi::export]
pub fn sample_ping_json() -> String {
    let envelope = Envelope::new(1, Body::Ping(Heartbeat { ts_ms: 0 }));
    serde_json::to_string(&envelope).unwrap_or_else(|e| format!("encode error: {e}"))
}

// ------------------------------------------------------------------ types

/// A device taking part in a connection (this phone, or the TV).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Peer {
    pub device_id: String,
    pub name: String,
    pub model: Option<String>,
    pub os_version: String,
    pub app_version: String,
}

impl From<Peer> for DeviceInfo {
    fn from(peer: Peer) -> Self {
        DeviceInfo {
            device_id: peer.device_id,
            name: peer.name,
            model: peer.model,
            os_version: peer.os_version,
            app_version: peer.app_version,
        }
    }
}

impl From<DeviceInfo> for Peer {
    fn from(device: DeviceInfo) -> Self {
        Peer {
            device_id: device.device_id,
            name: device.name,
            model: device.model,
            os_version: device.os_version,
            app_version: device.app_version,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DisconnectReason {
    /// Nothing was ever started.
    Initial,
    UserRequested,
    /// The TV runs an incompatible protocol version.
    VersionMismatch,
    /// This phone was removed from the TV's list.
    Revoked,
    /// Another phone is already connected to the TV.
    Busy,
    ProtocolError {
        message: String,
    },
}

impl From<CoreReason> for DisconnectReason {
    fn from(reason: CoreReason) -> Self {
        match reason {
            CoreReason::Initial => DisconnectReason::Initial,
            CoreReason::UserRequested => DisconnectReason::UserRequested,
            CoreReason::Rejected(RejectReason::VersionMismatch) => DisconnectReason::VersionMismatch,
            CoreReason::Rejected(RejectReason::Revoked) => DisconnectReason::Revoked,
            CoreReason::Rejected(RejectReason::Busy) => DisconnectReason::Busy,
            CoreReason::ProtocolError(message) => DisconnectReason::ProtocolError { message },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionState {
    Disconnected { reason: DisconnectReason },
    Discovering,
    Connecting,
    Pairing,
    Authenticating,
    Connected,
    Reconnecting { attempt: u32, next_in_ms: u64 },
}

impl From<CoreState> for ConnectionState {
    fn from(state: CoreState) -> Self {
        match state {
            CoreState::Disconnected(reason) => ConnectionState::Disconnected {
                reason: reason.into(),
            },
            CoreState::Discovering => ConnectionState::Discovering,
            CoreState::Connecting => ConnectionState::Connecting,
            CoreState::Pairing => ConnectionState::Pairing,
            CoreState::Authenticating => ConnectionState::Authenticating,
            CoreState::Connected => ConnectionState::Connected,
            CoreState::Reconnecting { attempt, next_in } => ConnectionState::Reconnecting {
                attempt,
                next_in_ms: next_in.as_millis() as u64,
            },
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    #[error("could not start the TV agent: {0}")]
    Start(String),
}

// ------------------------------------------------------------- controller

/// Implemented in Kotlin. Called from engine threads.
#[uniffi::export(with_foreign)]
pub trait ControllerListener: Send + Sync {
    fn on_connection_state(&self, state: ConnectionState);
    /// The TV introduced itself (sent after every successful connection).
    fn on_tv_info(&self, tv: Peer);
}

struct ControllerBridge(Arc<dyn ControllerListener>);

impl CoreControllerListener for ControllerBridge {
    fn on_connection_state(&self, state: CoreState) {
        self.0.on_connection_state(state.into());
    }

    fn on_event(&self, event: TvEvent) {
        if let TvEvent::Snapshot { state } = event {
            self.0.on_tv_info(state.device.into());
        }
    }
}

/// Phone side: connect to a TV and keep the connection alive.
#[derive(uniffi::Object)]
pub struct Controller {
    inner: CoreController,
}

#[uniffi::export]
impl Controller {
    #[uniffi::constructor]
    pub fn new(device: Peer, listener: Arc<dyn ControllerListener>) -> Arc<Self> {
        let inner = CoreController::new(
            runtime().handle(),
            device.into(),
            Arc::new(ControllerBridge(listener)),
            Timing::default(),
        );
        Arc::new(Self { inner })
    }

    /// Connect to a TV by IP address (or host name) and port. Replaces any current connection.
    pub fn connect(&self, host: String, port: u16) {
        self.inner.connect(host, port);
    }

    /// Disconnect and stop reconnecting.
    pub fn disconnect(&self) {
        self.inner.disconnect();
    }

    /// Call when the phone's network changed or came back, to retry without waiting.
    pub fn network_changed(&self) {
        self.inner.network_changed();
    }

    pub fn state(&self) -> ConnectionState {
        self.inner.state().into()
    }
}

// ------------------------------------------------------------------ agent

/// Implemented in Kotlin. Called from engine threads.
#[uniffi::export(with_foreign)]
pub trait AgentListener: Send + Sync {
    fn on_controller_connected(&self, controller: Peer);
    fn on_controller_disconnected(&self);
}

struct AgentBridge(Arc<dyn AgentListener>);

impl CoreAgentListener for AgentBridge {
    fn on_controller_connected(&self, controller: DeviceInfo) {
        self.0.on_controller_connected(controller.into());
    }

    fn on_controller_disconnected(&self) {
        self.0.on_controller_disconnected();
    }
}

/// TV side: listens for a phone.
#[derive(uniffi::Object)]
pub struct Agent {
    inner: CoreAgent,
}

#[uniffi::export]
impl Agent {
    /// Start listening on `port` (0 = any free port).
    #[uniffi::constructor]
    pub fn new(
        device: Peer,
        port: u16,
        listener: Arc<dyn AgentListener>,
    ) -> Result<Arc<Self>, EngineError> {
        let bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port);
        let inner = CoreAgent::start(
            runtime().handle(),
            bind,
            device.into(),
            Arc::new(AgentBridge(listener)),
            Timing::default(),
        )
        .map_err(|e| EngineError::Start(e.to_string()))?;
        Ok(Arc::new(Self { inner }))
    }

    /// The port actually bound.
    pub fn port(&self) -> u16 {
        self.inner.port()
    }

    pub fn stop(&self) {
        self.inner.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn version_mentions_protocol() {
        assert!(engine_version().contains("protocol v1"));
    }

    #[test]
    fn sample_ping_is_a_valid_envelope() {
        let parsed: Envelope = serde_json::from_str(&sample_ping_json()).expect("valid envelope");
        assert_eq!(parsed.body, Body::Ping(Heartbeat { ts_ms: 0 }));
    }

    #[test]
    fn states_convert_for_kotlin() {
        assert_eq!(
            ConnectionState::from(CoreState::initial()),
            ConnectionState::Disconnected {
                reason: DisconnectReason::Initial
            }
        );
        assert_eq!(
            ConnectionState::from(CoreState::Reconnecting {
                attempt: 3,
                next_in: Duration::from_millis(1500)
            }),
            ConnectionState::Reconnecting {
                attempt: 3,
                next_in_ms: 1500
            }
        );
        assert_eq!(
            DisconnectReason::from(CoreReason::Rejected(RejectReason::Busy)),
            DisconnectReason::Busy
        );
    }
}
