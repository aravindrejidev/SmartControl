# core-rust

Rust crates of the engine. The Cargo workspace root is the repository's top-level `Cargo.toml`
(it also contains `../shared-protocol`).

| Crate | Status | Responsibility |
|---|---|---|
| `sc-ffi` | Step 1, extended in 2 | UniFFI bindings (`cdylib`): `Controller`, `Agent`, listener interfaces, Kotlin-facing types |
| `uniffi-bindgen` | Step 1 | Runs the UniFFI generator in CI |
| `sc-transport` | Step 2 | TCP connection, frame read/write |
| `sc-session` | Step 2 | State machine, handshake, heartbeat, backoff, `DiscoveryProvider` trait (pairing in Step 4) |
| `sc-engine` | Step 2 | `Controller` and `Agent` API, event dispatch, Tokio runtime |

Dependency direction: `sc-ffi -> sc-engine -> sc-session -> sc-transport -> sc-protocol`.
