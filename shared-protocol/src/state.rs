//! Shared state types: what the Agent (TV) knows and reports.

use serde::{Deserialize, Serialize};

pub type SessionId = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// UUID generated on first launch.
    pub device_id: String,
    pub name: String,
    #[serde(default)]
    pub model: Option<String>,
    pub os_version: String,
    pub app_version: String,
}

/// What the Agent can currently do. Missing permissions show up here as `false`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capabilities {
    pub media_sessions: bool,
    pub active_app: bool,
    pub key_injection: bool,
    pub text_input: bool,
    pub app_launch: bool,
    pub artwork: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TvState {
    pub device: DeviceInfo,
    pub capabilities: Capabilities,
    pub media: MediaState,
    pub volume: VolumeState,
    #[serde(default)]
    pub active_app: Option<ActiveApp>,
    #[serde(default)]
    pub input_field: Option<InputField>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaState {
    pub sessions: Vec<MediaSession>,
    #[serde(default)]
    pub primary: Option<SessionId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackState {
    Stopped,
    Buffering,
    Playing,
    Paused,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaActionKind {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Seek,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaSession {
    pub id: SessionId,
    pub package: String,
    pub app_label: String,
    pub playback: PlaybackState,
    pub metadata: MediaMetadata,
    /// Valid at the moment the Controller receives it; the phone extrapolates while playing.
    pub position_ms: u64,
    pub speed: f32,
    pub supported: Vec<MediaActionKind>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaMetadata {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub artwork: Option<ArtworkRef>,
}

/// Reference to a binary blob (artwork, app icon) fetched with `request_artwork`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtworkRef {
    /// Hex of the first 16 bytes of SHA-256 of the blob.
    pub id: String,
    pub mime: String,
    pub bytes: u32,
    pub width: u16,
    pub height: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VolumeState {
    pub level: u16,
    pub max: u16,
    pub muted: bool,
    /// Volume is controlled elsewhere (HDMI-CEC / ARC); `level` may be meaningless.
    pub fixed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    Video,
    Music,
    Launcher,
    Settings,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveApp {
    pub package: String,
    pub label: String,
    #[serde(default)]
    pub activity: Option<String>,
    pub kind: AppKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKind {
    Text,
    Password,
    Number,
    Search,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputField {
    #[serde(default)]
    pub hint: Option<String>,
    /// `None` for password fields: their content is never sent.
    #[serde(default)]
    pub text: Option<String>,
    pub multiline: bool,
    pub kind: InputKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppInfo {
    pub package: String,
    pub label: String,
    #[serde(default)]
    pub icon: Option<ArtworkRef>,
}
