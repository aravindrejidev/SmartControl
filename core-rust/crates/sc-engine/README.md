# sc-engine

* `Controller` (phone): `connect`, `disconnect`, `network_changed`, `send`, `state`. A supervisor task owns the
  lifecycle: connect, heartbeat, reconnect with backoff, switch TV, stop. Reports through `ControllerListener`.
* `Agent` (TV): binds a port, accepts one controller at a time. A second phone gets `busy`; the same phone
  reconnecting replaces its stale connection. Answers `request_snapshot`; commands get `unsupported` until Step 3.

`tests/loopback.rs` runs both ends over real loopback sockets: connect, snapshot, reconnect after restart,
silent-peer detection, busy, takeover, user disconnect, version mismatch.
