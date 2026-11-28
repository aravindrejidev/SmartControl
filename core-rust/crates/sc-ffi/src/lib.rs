//! UniFFI surface of the Smart Control engine.
//!
//! Step 1 only exposes two smoke-test functions to prove that the whole chain works:
//! Rust (sc-protocol) -> cargo-ndk -> UniFFI -> Kotlin -> APK.
//! The real `Controller` / `Agent` API arrives in Step 2.

uniffi::setup_scaffolding!();

use sc_protocol::{Body, Envelope, Heartbeat, PROTOCOL_VERSION};

/// Human-readable engine version, e.g. `sc-ffi 0.1.0 (protocol v1)`.
#[uniffi::export]
pub fn engine_version() -> String {
    format!(
        "sc-ffi {} (protocol v{})",
        env!("CARGO_PKG_VERSION"),
        PROTOCOL_VERSION
    )
}

/// A real protocol message serialized with `sc-protocol`, to prove serde works on-device.
#[uniffi::export]
pub fn sample_ping_json() -> String {
    let envelope = Envelope::new(1, Body::Ping(Heartbeat { ts_ms: 0 }));
    serde_json::to_string(&envelope).unwrap_or_else(|e| format!("encode error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_mentions_protocol() {
        assert!(engine_version().contains("protocol v1"));
    }

    #[test]
    fn sample_ping_is_valid_json_envelope() {
        let json = sample_ping_json();
        let parsed: Envelope = serde_json::from_str(&json).expect("valid envelope");
        assert_eq!(parsed.body, Body::Ping(Heartbeat { ts_ms: 0 }));
    }
}
