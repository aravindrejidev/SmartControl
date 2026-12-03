# Smart Control

Context-aware smart controller for Android and Android TV.
A phone (**Controller**) talks to a TV (**Agent**) over the local Wi-Fi network.

Status: **Step 3 - Now Playing.** The phone shows what the TV is playing and controls play/pause/seek/next/previous and volume, on a Liquid Glass UI. The TV needs notification access enabled once. No pairing or remote (D-pad) controls yet.

## Layout

| Path | Purpose |
|------|---------|
| `shared-protocol/` | Rust crate: protocol types, framing, JSON fixtures. Single source of truth for the wire format. No I/O. |
| `core-rust/` | Rust crates: `sc-transport`, `sc-session`, `sc-engine`, `sc-ffi` (UniFFI), `uniffi-bindgen`. |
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

## Third-party code

See [docs/THIRD_PARTY.md](docs/THIRD_PARTY.md) (Liquid Glass components, Apache-2.0).
