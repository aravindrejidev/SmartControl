//! Every JSON fixture in `fixtures/v1/` must parse, survive a re-serialization,
//! and contain no fields the types silently ignore. Every message type needs a fixture.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use sc_protocol::Envelope;
use serde_json::Value;

/// `a` is contained in `b`: every key/value in `a` exists in `b`.
/// Extra keys in `b` (defaults added on serialization) are fine.
fn is_subset(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(ao), Value::Object(bo)) => ao
            .iter()
            .all(|(k, av)| bo.get(k).is_some_and(|bv| is_subset(av, bv))),
        (Value::Array(aa), Value::Array(ba)) => {
            aa.len() == ba.len() && aa.iter().zip(ba).all(|(x, y)| is_subset(x, y))
        }
        _ => a == b,
    }
}

#[test]
fn fixtures_roundtrip_and_cover_all_message_types() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/v1");
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut count = 0;

    for entry in fs::read_dir(&dir).expect("fixtures/v1 must exist") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let name = path.display().to_string();
        let text = fs::read_to_string(&path).unwrap();
        let original: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));

        let first: Envelope =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: parse failed: {e}"));
        let reserialized = serde_json::to_value(&first).unwrap();
        assert!(
            is_subset(&original, &reserialized),
            "{name}: fixture has fields the type ignores or changes.\n original: {original}\n roundtrip: {reserialized}"
        );

        let second: Envelope = serde_json::from_value(reserialized).unwrap();
        assert_eq!(first, second, "{name}: not stable across roundtrip");

        // Record the message kind covered.
        let t = original["body"]["t"].as_str().unwrap_or("?").to_string();
        seen.insert(match t.as_str() {
            "command" => format!(
                "command:{}",
                original["body"]["d"]["cmd"].as_str().unwrap_or("?")
            ),
            "event" => format!(
                "event:{}",
                original["body"]["d"]["ev"].as_str().unwrap_or("?")
            ),
            _ => t,
        });
        count += 1;
    }

    let expected: BTreeSet<String> = [
        "hello",
        "hello_ack",
        "pair_start",
        "pair_challenge",
        "pair_confirm",
        "pair_result",
        "auth_response",
        "auth_result",
        "ping",
        "pong",
        "bye",
        "error",
        "request_snapshot",
        "request_artwork",
        "request_app_list",
        "command:media",
        "command:volume",
        "command:key",
        "command:text",
        "command:launch_app",
        "command:system",
        "event:snapshot",
        "event:media_session_updated",
        "event:media_session_removed",
        "event:primary_session_changed",
        "event:position_sync",
        "event:volume_changed",
        "event:active_app_changed",
        "event:input_field_changed",
        "event:capabilities_changed",
        "event:artwork_ready",
        "event:app_list",
        "event:command_result",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let missing: Vec<_> = expected.difference(&seen).collect();
    assert!(missing.is_empty(), "no fixture for: {missing:?}");
    assert!(count >= expected.len(), "found only {count} fixtures");
}
