# sc-engine

* `Controller` (phone): `connect`, `disconnect`, `network_changed`, `send`, `state`. A supervisor task owns the
  lifecycle: connect, heartbeat, reconnect with backoff, switch TV, stop. Reports through `ControllerListener`.
* `Agent` (TV): binds a port, accepts one controller at a time. A second phone gets `busy`; the same phone
  reconnecting replaces its stale connection.
  * Publishes the TV's state: `update_media_session`, `remove_media_session`, `set_primary_session`,
    `sync_position`, `update_volume`, `update_capabilities`. Each updates the agent's own snapshot (so a phone that
    connects later sees it) and is sent as an event to the connected phone, in order.
  * Runs `media` and `volume` commands through a `PlatformHandler` on a blocking worker. Failures are always
    reported back; success only when the phone asked (`ack`). Other commands answer `unsupported` until later steps.

`tests/loopback.rs` runs both ends over real loopback sockets: connect, snapshot, reconnect after restart,
silent-peer detection, busy, takeover, user disconnect, version mismatch, media/volume commands reaching the handler,
handler failures reported, live state updates, and state in the snapshot for a late-connecting phone.
