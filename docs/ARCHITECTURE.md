# Architecture

## 1. Goals

- Low-latency control of an Android TV from a phone over LAN.
- One Rust engine for everything that must be fast, correct and shared: framing, sessions, pairing, heartbeat, reconnect.
- Kotlin only for what only Android can do: UI, system services, media sessions, input.
- UI never blocks on networking. Networking never knows about UI.

Non-goals (v1): internet/remote access, multiple simultaneous controllers writing state, iOS.

## 2. Layers

```
 mobile-app (Kotlin/Compose)                        tv-agent (Kotlin)
 ┌───────────────────────────────┐                  ┌───────────────────────────────┐
 │ Liquid Glass UI               │                  │ Setup screen (PIN/QR/IP)      │
 │ ViewModels (StateFlow)        │                  │ AgentService (foreground)     │
 │ EngineClient (wraps bindings) │                  │ Media / App / Input trackers  │
 └──────────────┬────────────────┘                  └──────────────┬────────────────┘
                │ UniFFI                                           │ UniFFI
 ┌──────────────▼──────────────────────────────────────────────────▼────────────────┐
 │ android/core-bindings  (generated Kotlin + libsc_ffi.so)                          │
 ├───────────────────────────────────────────────────────────────────────────────────┤
 │ core-rust:  sc-ffi -> sc-engine -> sc-session -> sc-transport                     │
 │                                         \-> shared-protocol (types + framing)     │
 └───────────────────────────────────────────────────────────────────────────────────┘
        Controller (phone)  <== one persistent TCP connection over LAN ==>  Agent (TV)
```

## 3. Who owns what

| Concern | Rust | Kotlin |
|---|---|---|
| Wire format, framing, serialization | yes | no |
| Connection state machine, backoff, heartbeat | yes | observes only |
| Pairing crypto, token verification | yes | stores token in secure storage |
| Discovery (mDNS) | defines `DiscoveryProvider` trait | implements it with `NsdManager` |
| Reading TV state (media, volume, app) | defines `Agent::update_*` | reads Android APIs, pushes updates |
| Executing commands on TV | calls `PlatformHandler` trait | implements it with Android APIs |
| UI state | emits typed state | maps to `StateFlow`, renders |

Rationale: `NsdManager` is more reliable on Android than a Rust mDNS stack (multicast locks, vendor quirks). Rust still drives the `Discovering` state through a trait, so the state machine stays in one place and is testable on CI with a fake provider.

## 4. FFI design (UniFFI, proc-macro style)

- `shared-protocol` types derive `uniffi::Record` / `uniffi::Enum` behind a `uniffi` cargo feature, so Kotlin gets the same types the wire uses. Kotlin never parses JSON.
- Two exported objects:
  - `Controller` (phone): `connect(tv)`, `disconnect()`, `send(command)`, `request_snapshot()`, `network_changed()`.
  - `Agent` (TV): `start(config)`, `stop()`, `update_media(..)`, `update_volume(..)`, `update_active_app(..)`, `update_input_field(..)`.
- Callback interfaces implemented in Kotlin:
  - `ControllerListener { on_connection_state, on_tv_event, on_artwork }`
  - `AgentListener { on_agent_state, on_pairing_pin, on_controller_connected }`
  - `PlatformHandler { media_action, volume_action, key, text, launch_app, list_apps }` (TV side)
  - `DiscoveryProvider { start, stop }` (phone side)
- A Tokio runtime is owned by Rust (2 worker threads). Exported async functions become Kotlin `suspend` functions; fire-and-forget calls (`send`) only enqueue and return immediately.
- Listeners are invoked from Rust threads. Kotlin handlers must only write into `MutableStateFlow` / `SharedFlow` and return.

## 5. Connection state machine (Controller side)

```
                 connect(tv)                         tcp+hello ok
 Disconnected ───────────────► Connecting ─────────────────────────┐
      ▲  ▲                         │ saved token?                  │
      │  │ user disconnect         ├─ yes ─► Authenticating ───────┤
      │  │ / fatal error           └─ no  ─► Pairing (PIN/QR) ─────┤
      │  │                                                         ▼
      │  └──────────────── give up ◄─────────────────────────── Connected
      │                                                             │ heartbeat lost / socket error
      │                                                             ▼
      └────────────── stop ◄────────────────────────────────── Reconnecting{attempt, next_in_ms}
 Discovering: entered from Disconnected when scanning for TVs; produces a list, then connect(tv).
```

- Heartbeat: Controller sends `ping` every 3 s; any received frame counts as liveness; 9 s of silence means dead.
- Backoff: 0.5 s, 1 s, 2 s, 4 s, 8 s, capped at 15 s, +/-20% jitter. `network_changed()` resets backoff and retries immediately.
- On every successful (re)connect the Agent sends a full `snapshot`, so the phone never has to reason about missed events.

## 6. Context-aware controls (phone side)

The phone derives a `ControlContext` from the latest `TvState`:

| Condition (first match wins) | Context | UI emphasis |
|---|---|---|
| `input_field` is present | `TextEntry` | text input sheet + keyboard |
| primary media session is Playing or Paused | `NowPlaying` | artwork, seek bar, transport, volume; buttons limited to `supported` actions |
| active app is a launcher | `Navigation` | D-pad / touchpad + app grid |
| otherwise | `Idle` | D-pad, volume, quick apps |

The mapping lives in Kotlin (`domain/`), not Rust, because it is presentation policy.

## 7. TV Agent: Android platform constraints

| Capability | API | Requirement / limitation |
|---|---|---|
| Media state + transport | `MediaSessionManager.getActiveSessions()` + `MediaController` | Needs Notification Access (a `NotificationListenerService` must be enabled in TV settings). Agent reports `capabilities.media_sessions=false` until granted. |
| Volume | `AudioManager` | If audio is routed to an HDMI-CEC/ARC device, volume may be fixed; Agent reports `volume.fixed=true`. |
| Active app / activity | Accessibility window events, or `UsageStatsManager` | Accessibility is tentative (also needed for input). Usage Access is the fallback. |
| Launch app | `getLeanbackLaunchIntentForPackage`, fallback `getLaunchIntentForPackage` | Listing apps needs `<queries>` for the leanback launcher intent or `QUERY_ALL_PACKAGES` (fine for sideloaded builds). |
| D-pad / Back / Home keys | **Hard problem** | Third-party apps cannot call `INJECT_EVENTS`. See options below. |
| Text input | `AccessibilityNodeInfo.ACTION_SET_TEXT` on the focused editable | Requires the Accessibility service. A custom IME is the alternative. |
| Background service | Foreground service | Must declare a valid `foregroundServiceType`; optional start on boot so the TV is reachable after reboot. |
| Native libs | cargo-ndk | Many TV boxes run a 32-bit userland. Build `arm64-v8a` **and** `armeabi-v7a`. Add `x86_64` for emulators. |

### Key injection options (decide in the Step 6 spike, not before)

A. **AccessibilityService**: global actions (Back, Home, Recents), focus traversal and click through the node tree, gestures through `dispatchGesture`. Works without extra protocols; fidelity for arbitrary apps varies.
B. **Android TV Remote Service v2 protocol**: the TV already runs it, so full key fidelity needs no Agent permissions. Rust can implement its pairing and key channel as a second transport used only for keys.
C. **Own IME**: only helps text entry.
D. **ADB loopback**: possible but fragile and needs developer options; last resort.

Recommendation: start with A, evaluate B if A feels limited. The first vertical slice deliberately avoids key injection.

## 8. Mobile app notes

- Connection lives while the app is in the foreground (v1). A media-style notification can come later.
- `ConnectivityManager` network callback calls `Controller.network_changed()`.
- Liquid Glass: blur/refraction effects typically need API 31+ (`RenderEffect`). Tentative `minSdk` 26 with a flat translucent fallback below 31. Final decision after the glass components are reviewed.
- Glass components live in `mobile-app/.../ui/glass/` and are used only through that package, so screens never depend on how glass is implemented.

## 9. CI/CD plan (GitHub Actions)

| Job | What | Notes |
|---|---|---|
| `rust` | `fmt`, `clippy -D warnings`, `cargo test --workspace` | Includes loopback integration tests with a fake TV Agent, so protocol and state machine are verified without devices. |
| `android-libs` | `cargo ndk` for 3 ABIs, then `uniffi-bindgen generate` | Uploads `jniLibs` + generated Kotlin as an artifact. |
| `apk-tv` | `./gradlew :tv-agent:assembleDebug` | Downloads `android-libs` artifact first. |
| `apk-mobile` | `./gradlew :mobile-app:assembleDebug` | Same. |

- Path filters: changes in `shared-protocol/` or `core-rust/` run everything; `tv-agent/` only runs the TV job; `mobile-app/` only the mobile job.
- Debug APKs are uploaded as workflow artifacts. Release signing (secrets) arrives in Step 7.
- Cargo and Gradle caches enabled.

## 10. Engineering rules

- `#![forbid(unsafe_code)]` in `shared-protocol`, `sc-transport`, `sc-session`, `sc-engine`. `unsafe` is allowed only where UniFFI requires it.
- Protocol changes are additive within a major version. New fields get defaults; unknown messages are ignored.
- Every message type has a JSON fixture in `shared-protocol/fixtures/v1/` and a round-trip test.
- Logging via `tracing`, forwarded to logcat through a listener.
