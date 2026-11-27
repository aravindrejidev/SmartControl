# Smart Control

Context-aware smart controller for Android and Android TV.
A phone (**Controller**) talks to a TV (**Agent**) over the local Wi-Fi network.

Status: **Step 0 - design docs and repository skeleton.** No application code yet.

## Layout

| Path | Purpose |
|------|---------|
| `shared-protocol/` | Rust crate: protocol types, framing, JSON fixtures. Single source of truth for the wire format. No I/O. |
| `core-rust/` | Rust crates: transport, session state machine, engine API, UniFFI bindings (`sc-ffi`). |
| `android/core-bindings/` | `:core-bindings` Gradle library: generated Kotlin bindings + native `.so` files. Shared by both apps. |
| `tv-agent/` | `:tv-agent` Android TV companion app (Kotlin, minimal UI, foreground service). |
| `mobile-app/` | `:mobile-app` full controller app (Kotlin, Jetpack Compose, Liquid Glass UI). |
| `.github/workflows/` | CI: Rust tests, NDK build, APK assembly. |
| `docs/` | Architecture, protocol, roadmap. |

## Docs

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- [docs/PROTOCOL.md](docs/PROTOCOL.md)
- [docs/ROADMAP.md](docs/ROADMAP.md)

## Conventions

- All builds run in GitHub Actions. Generated bindings and native libraries are never committed.
- App UI language is English. User-visible strings live in Android string resources.
- Tentative package names: `app.smartcontrol.tv` and `app.smartcontrol.mobile`.
