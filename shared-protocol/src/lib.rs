//! Smart Control wire protocol (v1).
//!
//! Pure data and encoding: no sockets, no async runtime, no Android.
//! The human-readable spec lives in `docs/PROTOCOL.md`.

#![forbid(unsafe_code)]

pub mod command;
pub mod envelope;
pub mod event;
pub mod frame;
pub mod hex_bytes;
pub mod session;
pub mod state;

pub use command::*;
pub use envelope::{Body, Envelope};
pub use event::*;
pub use session::*;
pub use state::*;

/// Current protocol major version.
pub const PROTOCOL_VERSION: u16 = 1;
