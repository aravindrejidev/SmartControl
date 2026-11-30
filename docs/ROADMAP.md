# Roadmap

Each step ends with something that builds in CI and is demonstrable. Deliverables come as a **patch zip** (only new/changed files) unless stated otherwise.

## Step 0 - Skeleton and design (done)
Folder structure, architecture, protocol draft, roadmap.

## Step 1 - Toolchain smoke test (done)
Goal: prove the hardest part early, because there is no local build.
- Cargo workspace; `shared-protocol` with the v1 types, JSON fixtures and round-trip tests.
- `sc-ffi` exposes one function (`engine_version()`); UniFFI generates Kotlin.
- Gradle multi-project: `:core-bindings`, `:tv-agent`, `:mobile-app` (each shows one screen that calls into Rust).
- GitHub Actions: `rust`, `android-libs` (3 ABIs), `apk-tv`, `apk-mobile`.
- Done when: both debug APKs download from the Actions run and show the Rust version string.

## Step 2 - Connection slice (done)
- `sc-transport` (framing over TCP), `sc-session` (state machine, heartbeat, backoff), `sc-engine` (`Controller`, `Agent`).
- Manual IP connect, no pairing yet. `hello`, `ping/pong`, `snapshot` with device info only.
- TV: foreground service + status screen (IP, port, connected controller).
- Phone: connect screen + live connection status chip.
- Rust loopback integration tests in CI.
- Done when: phone shows "Connected", survives Wi-Fi toggle with automatic reconnect.

## Step 2.5 - Liquid Glass foundation (in progress)
- Toolchain moved to the versions the Liquid Glass reference project is built with: AGP 9.3 (built-in Kotlin), Kotlin 2.4, Gradle 9.7, Compose 1.12, JDK 21, compileSdk 37. `targetSdk` stays 35.
- `io.github.kyant0:backdrop` and `shapes` as dependencies; the catalog's `LiquidButton`, `LiquidSlider`, `LiquidToggle`, `LiquidBottomTabs` (+ drag/highlight utilities) copied into `ui/glass/` with only package names changed.
- Own helpers on top: `GlassScaffold` (coloured background recorded as the backdrop), `GlassCard`, `GlassTextField`.
- Connect screen rebuilt on glass. TV screen no longer uses Material3.
- Done when: both APKs build and the connect screen shows glass.

## Step 3 - Now Playing slice (first real demo, built directly on glass)
- TV: `NotificationListenerService` + `MediaSessionManager` tracker -> `media_session_updated`, `position_sync`, `volume_changed`.
- TV: `PlatformHandler` executes `Media` and `Volume` commands.
- Phone: plain Compose Now Playing screen (title, artist, progress with local extrapolation, play/pause/next/prev/seek, volume). Styling goes through a small theme layer so the glass pass in Step 5 is a swap, not a rewrite.
- Done when: playing something on the TV shows live on the phone, and the controls work.

## Step 4 - Discovery, pairing, saved TVs
- `NsdManager` advertiser (TV) and `DiscoveryProvider` (phone).
- PIN and QR pairing with SPAKE2, token storage, challenge-response reconnect, revoke on TV.
- Saved TVs screen, connection status indicators.

## Step 5 - Liquid Glass pass
- Integrate the supplied Liquid Glass components into `ui/glass/` and rebuild screens on them (TV list, pairing, Now Playing).
- Decide `minSdk` and the fallback for devices without blur support.
- Attach the components before this step starts; sending them earlier lets Step 3 theme tokens match from the start.

## Step 6 - Remote, input, apps
- Spike first: key injection (Accessibility vs Android TV Remote protocol; see ARCHITECTURE section 7).
- D-pad / touchpad, Back / Home, text input with `input_field_changed`, app list and launcher, `active_app_changed`, artwork blobs.
- `ControlContext` switching on the phone.

## Step 7 - Hardening and release
- Post-auth stream encryption, artwork caching, lifecycle and battery behavior, error UX for every `CommandStatus`.
- Release signing via GitHub secrets, versioning, tagged release workflow.
- Raise `targetSdk` to the latest: apps targeting API 37 need the runtime "local network" permission to reach the TV, so request it (and explain why) before raising.
