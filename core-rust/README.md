# core-rust

Cargo workspace (root `Cargo.toml` is added in Step 1; it also includes `../shared-protocol`).

| Crate | Responsibility |
|---|---|
| `sc-transport` | TCP connection, frame read/write, backpressure |
| `sc-session` | Connection state machine, handshake, pairing, heartbeat, reconnect backoff, `DiscoveryProvider` trait |
| `sc-engine` | `Controller` and `Agent` public API, event dispatch, Tokio runtime ownership |
| `sc-ffi` | UniFFI bindings (`cdylib`), callback interfaces for Kotlin |

Dependency direction: `sc-ffi -> sc-engine -> sc-session -> sc-transport -> shared-protocol`.
