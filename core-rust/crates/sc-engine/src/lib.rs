//! Public Rust API of the Smart Control engine.
//!
//! * [`Controller`]: the phone side. Owns the connection lifecycle (connect, reconnect with
//!   backoff, heartbeat) and reports it through a [`ControllerListener`].
//! * [`Agent`]: the TV side. Listens for one controller at a time, publishes the TV's state as
//!   events and runs commands through a [`PlatformHandler`].
//!
//! Both are driven by a Tokio runtime handle supplied by the caller; none of their methods block.

#![forbid(unsafe_code)]

mod agent;
mod controller;

pub use agent::{Agent, AgentListener, PlatformHandler};
pub use controller::{Controller, ControllerListener};
