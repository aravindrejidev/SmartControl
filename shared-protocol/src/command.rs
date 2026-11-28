//! Commands: Controller (phone) -> Agent (TV).

use serde::{Deserialize, Serialize};

use crate::state::SessionId;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// `session_id = None` targets the primary session.
    Media {
        #[serde(default)]
        session_id: Option<SessionId>,
        action: MediaAction,
    },
    Volume {
        action: VolumeAction,
    },
    Key {
        key: RemoteKey,
        press: KeyPress,
    },
    Text {
        action: TextAction,
    },
    LaunchApp {
        package: String,
        #[serde(default)]
        activity: Option<String>,
        #[serde(default)]
        deep_link: Option<String>,
    },
    System {
        action: SystemAction,
    },
    /// Command from a newer protocol revision. The Agent answers `unsupported`.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MediaAction {
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    Next,
    Previous,
    SeekTo { position_ms: u64 },
    SeekBy { delta_ms: i64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VolumeAction {
    Up,
    Down,
    Set { level: u16 },
    SetMute { muted: bool },
    ToggleMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteKey {
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    DpadCenter,
    Back,
    Home,
    Menu,
    Recents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPress {
    Click,
    LongPress,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TextAction {
    Replace { text: String },
    Append { text: String },
    Backspace { count: u16 },
    Clear,
    Submit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SystemAction {
    OpenSettings,
}
