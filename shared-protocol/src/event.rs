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

impl TvState {
    /// Apply one event to this state. Used by the phone to mirror the TV's state, and by the
    /// agent to keep its own snapshot in step with the events it sends.
    pub fn apply(&mut self, event: &TvEvent) {
        match event {
            TvEvent::Snapshot { state } => *self = (**state).clone(),
            TvEvent::MediaSessionUpdated { session } => {
                let session = (**session).clone();
                match self.media.sessions.iter_mut().find(|s| s.id == session.id) {
                    Some(existing) => *existing = session,
                    None => self.media.sessions.push(session),
                }
            }
            TvEvent::MediaSessionRemoved { session_id } => {
                self.media.sessions.retain(|s| &s.id != session_id);
                if self.media.primary.as_ref() == Some(session_id) {
                    self.media.primary = None;
                }
            }
            TvEvent::PrimarySessionChanged { session_id } => {
                self.media.primary = session_id.clone();
            }
            TvEvent::PositionSync {
                session_id,
                position_ms,
                speed,
            } => {
                if let Some(session) = self.media.sessions.iter_mut().find(|s| &s.id == session_id)
                {
                    session.position_ms = *position_ms;
                    session.speed = *speed;
                }
            }
            TvEvent::VolumeChanged { volume } => self.volume = volume.clone(),
            TvEvent::ActiveAppChanged { app } => self.active_app = app.clone(),
            TvEvent::InputFieldChanged { field } => self.input_field = field.clone(),
            TvEvent::CapabilitiesChanged { capabilities } => {
                self.capabilities = capabilities.clone()
            }
            TvEvent::ArtworkReady { .. }
            | TvEvent::AppList { .. }
            | TvEvent::CommandResult { .. }
            | TvEvent::Unknown => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        Capabilities, DeviceInfo, MediaActionKind, MediaMetadata, MediaState, PlaybackState,
    };

    fn state() -> TvState {
        TvState {
            device: DeviceInfo {
                device_id: "tv".into(),
                name: "TV".into(),
                model: None,
                os_version: "12".into(),
                app_version: "0.0.0".into(),
            },
            capabilities: Capabilities::default(),
            media: MediaState::default(),
            volume: VolumeState {
                level: 3,
                max: 15,
                muted: false,
                fixed: false,
            },
            active_app: None,
            input_field: None,
        }
    }

    fn session(id: &str, position_ms: u64) -> MediaSession {
        MediaSession {
            id: id.into(),
            package: "com.example.player".into(),
            app_label: "Player".into(),
            playback: PlaybackState::Playing,
            metadata: MediaMetadata::default(),
            position_ms,
            speed: 1.0,
            supported: vec![MediaActionKind::Play, MediaActionKind::Pause],
        }
    }

    fn update(s: MediaSession) -> TvEvent {
        TvEvent::MediaSessionUpdated {
            session: Box::new(s),
        }
    }

    #[test]
    fn session_update_inserts_then_replaces() {
        let mut tv = state();
        tv.apply(&update(session("a", 0)));
        tv.apply(&update(session("b", 0)));
        assert_eq!(tv.media.sessions.len(), 2);

        tv.apply(&update(session("a", 5000)));
        assert_eq!(tv.media.sessions.len(), 2);
        assert_eq!(tv.media.sessions[0].position_ms, 5000);
    }

    #[test]
    fn removing_the_primary_session_clears_primary() {
        let mut tv = state();
        tv.apply(&update(session("a", 0)));
        tv.apply(&TvEvent::PrimarySessionChanged {
            session_id: Some("a".into()),
        });
        assert_eq!(tv.media.primary.as_deref(), Some("a"));

        tv.apply(&TvEvent::MediaSessionRemoved {
            session_id: "a".into(),
        });
        assert!(tv.media.sessions.is_empty());
        assert_eq!(tv.media.primary, None);
    }

    #[test]
    fn position_sync_updates_only_the_named_session() {
        let mut tv = state();
        tv.apply(&update(session("a", 0)));
        tv.apply(&update(session("b", 0)));
        tv.apply(&TvEvent::PositionSync {
            session_id: "b".into(),
            position_ms: 42_000,
            speed: 0.0,
        });
        assert_eq!(tv.media.sessions[0].position_ms, 0);
        assert_eq!(tv.media.sessions[1].position_ms, 42_000);
        assert_eq!(tv.media.sessions[1].speed, 0.0);
    }

    #[test]
    fn volume_and_capabilities_are_replaced() {
        let mut tv = state();
        tv.apply(&TvEvent::VolumeChanged {
            volume: VolumeState {
                level: 9,
                max: 15,
                muted: true,
                fixed: false,
            },
        });
        assert_eq!(tv.volume.level, 9);
        assert!(tv.volume.muted);

        tv.apply(&TvEvent::CapabilitiesChanged {
            capabilities: Capabilities {
                media_sessions: true,
                ..Capabilities::default()
            },
        });
        assert!(tv.capabilities.media_sessions);
    }

    #[test]
    fn snapshot_replaces_everything() {
        let mut tv = state();
        tv.apply(&update(session("old", 0)));

        let mut fresh = state();
        fresh.media.sessions.push(session("new", 1));
        tv.apply(&TvEvent::Snapshot {
            state: Box::new(fresh.clone()),
        });
        assert_eq!(tv, fresh);
    }

    #[test]
    fn events_without_state_effect_are_ignored() {
        let mut tv = state();
        let before = tv.clone();
        tv.apply(&TvEvent::CommandResult {
            status: CommandStatus::Ok,
        });
        tv.apply(&TvEvent::Unknown);
        assert_eq!(tv, before);
    }
}
