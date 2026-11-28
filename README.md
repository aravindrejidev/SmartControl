# Smart Control

Context-aware smart controller for Android and Android TV.
A phone (**Controller**) talks to a TV (**Agent**) over the local Wi-Fi network.

Status: **Step 1 - toolchain smoke test.** Protocol types, UniFFI bridge, two stub apps and CI. No connection logic yet.

## Layout

| Path | Purpose |
|------|---------|
| `shared-protocol/` | Rust crate: protocol types, framing, JSON fixtures. Single source of truth for the wire format. No I/O. |
| `core-rust/` | Rust crates: `sc-ffi` (UniFFI bindings) and `uniffi-bindgen` now; transport, session and engine crates arrive in Step 2. |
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

## Building

Everything builds in GitHub Actions (`.github/workflows/ci.yml`). Open the Actions tab, pick the latest run and download
`smart-control-tv-agent-debug` and `smart-control-mobile-app-debug` from **Artifacts**.
