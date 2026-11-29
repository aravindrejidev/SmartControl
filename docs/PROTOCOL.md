# Smart Control Protocol v1 (draft)

Roles:

- **Controller**: the phone. Always opens the connection.
- **Agent**: the TV app. Listens on a TCP port (tentative default `48210`) and advertises `_smartcontrol._tcp` via mDNS.

The authoritative definitions are the Rust types in `shared-protocol/src/` (crate `sc-protocol`); the JSON examples in `shared-protocol/fixtures/v1/` are tested against them in CI. The sketches below are for reading.

## 1. Transport and framing

One persistent TCP connection per Controller/Agent pair. (WebSocket is not needed on a LAN; an adapter can be added later for browser tooling.)

```
 0        4      5
 +--------+------+---------------------+
 | len    | kind | payload             |
 | u32 BE | u8   | (len - 1 bytes)     |
 +--------+------+---------------------+
```

- `len` counts `kind` + `payload`. Maximum 64 KiB per frame.
- `kind = 0x01`: **control frame**, payload is a UTF-8 JSON `Envelope`.
- `kind = 0x02`: **blob chunk**, used for artwork and app icons:
  `blob_id[16] | offset u32 BE | total u32 BE | data...`
  `blob_id` is the first 16 bytes of SHA-256 of the full blob, so the phone can cache by id and skip duplicates.

JSON is used for control frames in v1 for debuggability. Switching to a binary encoding later only changes `kind`.

## 2. Envelope

```json
{ "v": 1, "seq": 42, "re": null, "ack": false,
  "body": { "t": "command", "d": { "cmd": "media", "session_id": null,
            "action": { "type": "seek_to", "position_ms": 83000 } } } }
```

| Field | Meaning |
|---|---|
| `v` | Protocol major version |
| `seq` | Sender-monotonic u64 |
| `re` | Optional: `seq` of the message this one answers |
| `ack` | Controller asks for `command_result` even on success. Failures are always reported. |
| `body` | Adjacently tagged message: `t` = type, `d` = data |

Forward compatibility: unknown `t`, `ev` and `cmd` values decode to an `Unknown` variant, unknown fields are ignored, and unknown frame kinds are skipped. Binary fields (nonces, MACs, tokens) are lowercase hex strings in JSON.

## 3. Session messages

### 3.1 Handshake

Controller -> Agent:

| `t` | Data |
|---|---|
| `hello` | `min_version`, `max_version`, `device: DeviceInfo`, `role: "controller"` |

Agent -> Controller:

| `t` | Data |
|---|---|
| `hello_ack` | `accepted`, `version`, `device: DeviceInfo`, `auth: AuthMode` |

```rust
pub enum AuthMode {
    Open,                                // development only, see below
    PairingRequired,
    Challenge { nonce: Vec<u8> },
    Rejected { reason: RejectReason },   // VersionMismatch | Revoked | Busy
}
```

`Open` means "no authentication": the Agent accepts any controller on the LAN, one at a time. It exists so the connection layer can be built and tested before pairing (Step 4) and is removed then. Admission rules in the meantime: a second controller with a different `device_id` is answered with `rejected{ busy }`; the same `device_id` reconnecting replaces the old connection (the TV may not yet have noticed that the old one died), which is told `bye{ "replaced" }`.

### 3.2 First-time pairing (PIN or QR)

```
Controller                              Agent
 hello ─────────────────────────────►
        ◄───────────────────────────── hello_ack{ auth: pairing_required }
 pair_start{ spake_msg } ───────────►   (Agent shows 6-digit PIN / QR)
        ◄───────────────────────────── pair_challenge{ spake_msg }
 pair_confirm{ mac } ───────────────►   (user typed or scanned the PIN)
        ◄───────────────────────────── pair_result{ ok, mac, sealed_token }
        ◄───────────────────────────── snapshot
```

- SPAKE2 with the PIN as the password derives a shared secret; neither side can be brute-forced offline from a sniffed exchange beyond the PIN's own entropy, and the Agent limits to 5 attempts per PIN.
- `sealed_token` is a random 32-byte token encrypted and authenticated with a key derived from that secret. Both sides store it. The Agent keeps a list of paired controllers and can revoke any.
- QR payload: `{ "host": "...", "port": 48210, "pin": "123456", "agent_id": "..." }`.

### 3.3 Reconnect to a known TV

```
 hello{ device_id } ───────────────►
        ◄───────────────────────────── hello_ack{ auth: challenge{ nonce } }
 auth_response{ hmac } ─────────────►   hmac = HMAC-SHA256(token, nonce || controller_id || agent_id)
        ◄───────────────────────────── auth_result{ ok }
        ◄───────────────────────────── snapshot
```

### 3.4 Keep-alive and teardown

| `t` | Direction | Data |
|---|---|---|
| `ping` / `pong` | C -> A / A -> C | `ts_ms` |
| `bye` | both | `reason` |
| `error` | both | `code`, `message` |

Controller pings every 3 s. Any frame counts as liveness; 9 s of silence = connection dead.

Transport encryption of the post-auth stream (ChaCha20-Poly1305, key derived from the token and both nonces) is planned for Step 7. Until then the stream is authenticated at connect time only.

## 4. Shared state (sketch)

```rust
pub type SessionId = String;

pub struct DeviceInfo {
    pub device_id: String,        // UUID, generated on first launch
    pub name: String,
    pub model: Option<String>,
    pub os_version: String,
    pub app_version: String,
}

pub struct Capabilities {
    pub media_sessions: bool,     // Notification Access granted
    pub active_app: bool,
    pub key_injection: bool,
    pub text_input: bool,
    pub app_launch: bool,
    pub artwork: bool,
}

pub struct TvState {
    pub device: DeviceInfo,
    pub capabilities: Capabilities,
    pub media: MediaState,
    pub volume: VolumeState,
    pub active_app: Option<ActiveApp>,
    pub input_field: Option<InputField>,
}

pub struct MediaState {
    pub sessions: Vec<MediaSession>,
    pub primary: Option<SessionId>,
}

pub struct MediaSession {
    pub id: SessionId,
    pub package: String,
    pub app_label: String,
    pub playback: PlaybackState,          // Stopped | Buffering | Playing | Paused | Error
    pub metadata: MediaMetadata,
    pub position_ms: u64,
    pub speed: f32,
    pub supported: Vec<MediaActionKind>,  // Play | Pause | Stop | Next | Previous | Seek
}

pub struct MediaMetadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    pub artwork: Option<ArtworkRef>,
}

pub struct ArtworkRef { pub id: String, pub mime: String, pub bytes: u32, pub width: u16, pub height: u16 }

pub struct VolumeState { pub level: u16, pub max: u16, pub muted: bool, pub fixed: bool }

pub struct ActiveApp {
    pub package: String,
    pub label: String,
    pub activity: Option<String>,
    pub kind: AppKind,                    // Video | Music | Launcher | Settings | Other
}

pub struct InputField {
    pub hint: Option<String>,
    pub text: Option<String>,             // None for password fields: never sent
    pub multiline: bool,
    pub kind: InputKind,                  // Text | Password | Number | Search
}

pub struct AppInfo { pub package: String, pub label: String, pub icon: Option<ArtworkRef> }
```

Position model: `position_ms` + `speed` are valid at the moment the phone receives them. While `playback = Playing` the phone extrapolates locally (`position + elapsed * speed`), so no per-second position traffic is needed.

## 5. Events: TV -> Phone

Sent as `body.t = "event"`; `d.ev` selects the kind.

| `ev` | Data | Sent when |
|---|---|---|
| `snapshot` | `state: TvState` | After auth, and on `request_snapshot` |
| `media_session_updated` | `session: MediaSession` | Metadata, playback state or supported actions changed |
| `media_session_removed` | `session_id` | Session ended |
| `primary_session_changed` | `session_id?` | Agent's choice of "main" session changed |
| `position_sync` | `session_id`, `position_ms`, `speed` | Seek, play/pause, speed change, and every 5 s while playing |
| `volume_changed` | `volume: VolumeState` | Any volume or mute change |
| `active_app_changed` | `app: ActiveApp?` | Foreground app or activity changed |
| `input_field_changed` | `field: InputField?` | A text field gained or lost focus |
| `capabilities_changed` | `capabilities: Capabilities` | e.g. user just granted Notification Access |
| `artwork_ready` | `artwork: ArtworkRef` | New artwork available; phone may request it |
| `app_list` | `apps: Vec<AppInfo>`, `revision` | Reply to `request_app_list` |
| `command_result` | `status: CommandStatus` (envelope `re` = command's `seq`) | Failure, or success when `ack = true` |

```rust
pub enum CommandStatus {          // JSON: { "code": "ok" | "unsupported" | "permission_missing" | ... }
    Ok,
    Unsupported,
    NoActiveSession,
    PermissionMissing { permission: String },   // drives UI hints such as "Enable Notification Access on the TV"
    Failed { message: String },
}
```

## 6. Commands: Phone -> TV

Sent as `body.t = "command"`; `d.cmd` selects the kind.

```rust
pub enum Command {
    Media    { session_id: Option<SessionId>, action: MediaAction },   // None = primary session
    Volume   { action: VolumeAction },
    Key      { key: RemoteKey, press: KeyPress },
    Text     { action: TextAction },
    LaunchApp{ package: String, activity: Option<String>, deep_link: Option<String> },
    System   { action: SystemAction },
}

pub enum MediaAction  { Play, Pause, TogglePlayPause, Stop, Next, Previous,
                        SeekTo { position_ms: u64 }, SeekBy { delta_ms: i64 } }
pub enum VolumeAction { Up, Down, Set { level: u16 }, SetMute { muted: bool }, ToggleMute }
pub enum RemoteKey    { DpadUp, DpadDown, DpadLeft, DpadRight, DpadCenter, Back, Home, Menu, Recents }
pub enum KeyPress     { Click, LongPress }
pub enum TextAction   { Replace { text: String }, Append { text: String },
                        Backspace { count: u16 }, Clear, Submit }
pub enum SystemAction { OpenSettings }                                   // reserved for growth
```

Other Controller -> Agent requests: `request_snapshot`, `request_artwork { id }`, `request_app_list`.

Rules:

- Commands are processed in order per connection.
- `Key` and `Volume::Set` are fire-and-forget (`ack = false`). The Controller coalesces `Volume::Set` to at most 10 per second while a slider is dragged.
- `Media`, `LaunchApp` and `Text::Submit` normally set `ack = true` so the UI can show failure.
- A touchpad is a UI feature: gestures map to `Key` commands on the phone. No pointer messages in v1.

## 7. Versioning

- `PROTOCOL_VERSION = 1`. `hello` carries `min_version` / `max_version`; the Agent picks the highest common one or answers `hello_ack{ accepted:false, auth: rejected{ version_mismatch } }`.
- Within a version: add fields with defaults, add message types, never repurpose or remove.

## 8. Fixtures and tests

- `shared-protocol/fixtures/v1/*.json`: one example per message type.
- Rust tests parse every fixture, re-serialize, and compare.
- Integration tests in `core-rust` run a fake Agent and a Controller over loopback: handshake, pairing, snapshot, command, heartbeat loss, reconnect with backoff.
