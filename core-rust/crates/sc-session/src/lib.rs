//! Session layer: everything between "we have a byte stream" and "we exchange messages".
//!
//! * [`state`]: connection states shared by UI and engine
//! * [`timing`]: heartbeat and backoff constants
//! * [`backoff`]: reconnect delays with jitter
//! * [`handshake`]: `hello` / `hello_ack` on both sides
//! * [`link`]: a running connection with heartbeat, liveness watchdog and outgoing queue

#![forbid(unsafe_code)]

pub mod backoff;
pub mod handshake;
pub mod link;
pub mod state;
pub mod timing;

pub use backoff::Backoff;
pub use handshake::{
    controller_handshake, read_hello, send_hello_ack, supports_version, HandshakeError,
};
pub use link::{
    spawn_link, LinkClosed, LinkConfig, LinkExit, LinkHandle, LinkParts, SeqCounter,
};
pub use state::{ConnectionState, DisconnectReason};
pub use timing::Timing;
