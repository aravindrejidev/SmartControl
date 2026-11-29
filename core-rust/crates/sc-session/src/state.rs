use std::time::Duration;

use sc_protocol::RejectReason;

/// Why the controller is not connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisconnectReason {
    /// Nothing was ever started.
    Initial,
    /// The user asked to disconnect.
    UserRequested,
    /// The TV refused the connection. Not retried automatically.
    Rejected(RejectReason),
    /// The TV spoke a protocol this build cannot handle. Not retried automatically.
    ProtocolError(String),
}

/// Lifecycle of the phone's connection to a TV.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected(DisconnectReason),
    Discovering,
    Connecting,
    Pairing,
    Authenticating,
    Connected,
    Reconnecting { attempt: u32, next_in: Duration },
}

impl ConnectionState {
    pub fn initial() -> Self {
        ConnectionState::Disconnected(DisconnectReason::Initial)
    }

    pub fn is_connected(&self) -> bool {
        matches!(self, ConnectionState::Connected)
    }
}
