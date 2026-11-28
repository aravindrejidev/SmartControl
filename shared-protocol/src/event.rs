//! Events: Agent (TV) -> Controller (phone).

use serde::{Deserialize, Serialize};

use crate::state::{
    ActiveApp, AppInfo, ArtworkRef, Capabilities, InputField, MediaSession, SessionId, TvState,
    VolumeState,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum TvEvent {
    /// Full state. Sent after authentication and on `request_snapshot`.
    Snapshot {
        state: Box<TvState>,
    },
    MediaSessionUpdated {
        session: Box<MediaSession>,
    },
    MediaSessionRemoved {
        session_id: SessionId,
    },
    PrimarySessionChanged {
        #[serde(default)]
        session_id: Option<SessionId>,
    },
    PositionSync {
        session_id: SessionId,
        position_ms: u64,
        speed: f32,
    },
    VolumeChanged {
        volume: VolumeState,
    },
    ActiveAppChanged {
        #[serde(default)]
        app: Option<ActiveApp>,
    },
    InputFieldChanged {
        #[serde(default)]
        field: Option<InputField>,
    },
    CapabilitiesChanged {
        capabilities: Capabilities,
    },
    ArtworkReady {
        artwork: ArtworkRef,
    },
    AppList {
        apps: Vec<AppInfo>,
        revision: u64,
    },
    /// Answer to a command; the envelope's `re` holds the command's `seq`.
    CommandResult {
        status: CommandStatus,
    },
    /// Event from a newer protocol revision. Ignored by receivers.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CommandStatus {
    Ok,
    Unsupported,
    NoActiveSession,
    /// Drives UI hints such as "Enable Notification Access on the TV".
    PermissionMissing {
        permission: String,
    },
    Failed {
        message: String,
    },
}
