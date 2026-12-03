//! UniFFI surface of the Smart Control engine.
//!
//! The types below are deliberately separate from `sc-protocol`: they are the shape Kotlin
//! sees (plain records and enums), so the wire protocol can evolve without touching the apps.
//!
//! Every exported method returns immediately. Results and state changes arrive through the
//! listener interfaces, on engine threads: Kotlin handlers must only publish into a
//! `StateFlow` and return.

uniffi::setup_scaffolding!();

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock};

use sc_engine::{
    Agent as CoreAgent, AgentListener as CoreAgentListener, Controller as CoreController,
    ControllerListener as CoreControllerListener, PlatformHandler as CorePlatformHandler,
};
use sc_protocol::{Body, DeviceInfo, Envelope, Heartbeat, RejectReason, TvEvent, TvState, PROTOCOL_VERSION};
use sc_session::{ConnectionState as CoreState, DisconnectReason as CoreReason, Timing};

// ---------------------------------------------------------------- runtime

static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// One small Tokio runtime shared by every controller and agent in the process.
fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("sc-engine")
            .enable_all()
            .build()
            .expect("failed to start the Smart Control runtime")
    })
}

// ------------------------------------------------------------ smoke tests

/// Human-readable engine version, e.g. `sc-ffi 0.3.0 (protocol v1)`.
#[uniffi::export]
pub fn engine_version() -> String {
    format!(
        "sc-ffi {} (protocol v{})",
        env!("CARGO_PKG_VERSION"),
        PROTOCOL_VERSION
    )
}

/// A real protocol message serialized with `sc-protocol`.
#[uniffi::export]
pub fn sample_ping_json() -> String {
    let envelope = Envelope::new(1, Body::Ping(Heartbeat { ts_ms: 0 }));
    serde_json::to_string(&envelope).unwrap_or_else(|e| format!("encode error: {e}"))
}

// ------------------------------------------------------- connection types

/// A device taking part in a connection (this phone, or the TV).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Peer {
    pub device_id: String,
    pub name: String,
    pub model: Option<String>,
    pub os_version: String,
    pub app_version: String,
}

impl From<Peer> for DeviceInfo {
    fn from(peer: Peer) -> Self {
        DeviceInfo {
            device_id: peer.device_id,
            name: peer.name,
            model: peer.model,
            os_version: peer.os_version,
            app_version: peer.app_version,
        }
    }
}

impl From<DeviceInfo> for Peer {
    fn from(device: DeviceInfo) -> Self {
        Peer {
            device_id: device.device_id,
            name: device.name,
            model: device.model,
            os_version: device.os_version,
            app_version: device.app_version,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DisconnectReason {
    /// Nothing was ever started.
    Initial,
    UserRequested,
    /// The TV runs an incompatible protocol version.
    VersionMismatch,
    /// This phone was removed from the TV's list.
    Revoked,
    /// Another phone is already connected to the TV.
    Busy,
    ProtocolError {
        message: String,
    },
}

impl From<CoreReason> for DisconnectReason {
    fn from(reason: CoreReason) -> Self {
        match reason {
            CoreReason::Initial => DisconnectReason::Initial,
            CoreReason::UserRequested => DisconnectReason::UserRequested,
            CoreReason::Rejected(RejectReason::VersionMismatch) => DisconnectReason::VersionMismatch,
            CoreReason::Rejected(RejectReason::Revoked) => DisconnectReason::Revoked,
            CoreReason::Rejected(RejectReason::Busy) => DisconnectReason::Busy,
            CoreReason::ProtocolError(message) => DisconnectReason::ProtocolError { message },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ConnectionState {
    Disconnected { reason: DisconnectReason },
    Discovering,
    Connecting,
    Pairing,
    Authenticating,
    Connected,
    Reconnecting { attempt: u32, next_in_ms: u64 },
}

impl From<CoreState> for ConnectionState {
    fn from(state: CoreState) -> Self {
        match state {
            CoreState::Disconnected(reason) => ConnectionState::Disconnected {
                reason: reason.into(),
            },
            CoreState::Discovering => ConnectionState::Discovering,
            CoreState::Connecting => ConnectionState::Connecting,
            CoreState::Pairing => ConnectionState::Pairing,
            CoreState::Authenticating => ConnectionState::Authenticating,
            CoreState::Connected => ConnectionState::Connected,
            CoreState::Reconnecting { attempt, next_in } => ConnectionState::Reconnecting {
                attempt,
                next_in_ms: next_in.as_millis() as u64,
            },
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    #[error("could not start the TV agent: {0}")]
    Start(String),
}

// ------------------------------------------------------------- media types

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PlaybackState {
    Stopped,
    Buffering,
    Playing,
    Paused,
    Error,
}

impl From<sc_protocol::PlaybackState> for PlaybackState {
    fn from(value: sc_protocol::PlaybackState) -> Self {
        match value {
            sc_protocol::PlaybackState::Stopped => PlaybackState::Stopped,
            sc_protocol::PlaybackState::Buffering => PlaybackState::Buffering,
            sc_protocol::PlaybackState::Playing => PlaybackState::Playing,
            sc_protocol::PlaybackState::Paused => PlaybackState::Paused,
            sc_protocol::PlaybackState::Error => PlaybackState::Error,
        }
    }
}

impl From<PlaybackState> for sc_protocol::PlaybackState {
    fn from(value: PlaybackState) -> Self {
        match value {
            PlaybackState::Stopped => sc_protocol::PlaybackState::Stopped,
            PlaybackState::Buffering => sc_protocol::PlaybackState::Buffering,
            PlaybackState::Playing => sc_protocol::PlaybackState::Playing,
            PlaybackState::Paused => sc_protocol::PlaybackState::Paused,
            PlaybackState::Error => sc_protocol::PlaybackState::Error,
        }
    }
}

/// Which transport controls a media session supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MediaActionKind {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Seek,
}

impl From<sc_protocol::MediaActionKind> for MediaActionKind {
    fn from(value: sc_protocol::MediaActionKind) -> Self {
        match value {
            sc_protocol::MediaActionKind::Play => MediaActionKind::Play,
            sc_protocol::MediaActionKind::Pause => MediaActionKind::Pause,
            sc_protocol::MediaActionKind::Stop => MediaActionKind::Stop,
            sc_protocol::MediaActionKind::Next => MediaActionKind::Next,
            sc_protocol::MediaActionKind::Previous => MediaActionKind::Previous,
            sc_protocol::MediaActionKind::Seek => MediaActionKind::Seek,
        }
    }
}

impl From<MediaActionKind> for sc_protocol::MediaActionKind {
    fn from(value: MediaActionKind) -> Self {
        match value {
            MediaActionKind::Play => sc_protocol::MediaActionKind::Play,
            MediaActionKind::Pause => sc_protocol::MediaActionKind::Pause,
            MediaActionKind::Stop => sc_protocol::MediaActionKind::Stop,
            MediaActionKind::Next => sc_protocol::MediaActionKind::Next,
            MediaActionKind::Previous => sc_protocol::MediaActionKind::Previous,
            MediaActionKind::Seek => sc_protocol::MediaActionKind::Seek,
        }
    }
}

/// One app's media session on the TV (YouTube, Spotify, ...).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MediaSessionInfo {
    pub id: String,
    pub package_name: String,
    pub app_label: String,
    pub playback: PlaybackState,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// Valid when received; the phone extrapolates while `playback` is `Playing`.
    pub position_ms: u64,
    pub speed: f32,
    pub supported: Vec<MediaActionKind>,
}

impl From<sc_protocol::MediaSession> for MediaSessionInfo {
    fn from(s: sc_protocol::MediaSession) -> Self {
        MediaSessionInfo {
            id: s.id,
            package_name: s.package,
            app_label: s.app_label,
            playback: s.playback.into(),
            title: s.metadata.title,
            artist: s.metadata.artist,
            album: s.metadata.album,
            duration_ms: s.metadata.duration_ms,
            position_ms: s.position_ms,
            speed: s.speed,
            supported: s.supported.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<MediaSessionInfo> for sc_protocol::MediaSession {
    fn from(s: MediaSessionInfo) -> Self {
        sc_protocol::MediaSession {
            id: s.id,
            package: s.package_name,
            app_label: s.app_label,
            playback: s.playback.into(),
            metadata: sc_protocol::MediaMetadata {
                title: s.title,
                artist: s.artist,
                album: s.album,
                duration_ms: s.duration_ms,
                artwork: None,
            },
            position_ms: s.position_ms,
            speed: s.speed,
            supported: s.supported.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct VolumeInfo {
    pub level: u16,
    pub max: u16,
    pub muted: bool,
    /// Volume is controlled elsewhere (HDMI-CEC / ARC); `level` may be meaningless.
    pub fixed: bool,
}

impl From<sc_protocol::VolumeState> for VolumeInfo {
    fn from(v: sc_protocol::VolumeState) -> Self {
        VolumeInfo {
            level: v.level,
            max: v.max,
            muted: v.muted,
            fixed: v.fixed,
        }
    }
}

impl From<VolumeInfo> for sc_protocol::VolumeState {
    fn from(v: VolumeInfo) -> Self {
        sc_protocol::VolumeState {
            level: v.level,
            max: v.max,
            muted: v.muted,
            fixed: v.fixed,
        }
    }
}

/// What the TV app can currently do. `false` usually means a missing permission on the TV.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct CapabilitiesInfo {
    pub media_sessions: bool,
    pub active_app: bool,
    pub key_injection: bool,
    pub text_input: bool,
    pub app_launch: bool,
    pub artwork: bool,
}

impl From<sc_protocol::Capabilities> for CapabilitiesInfo {
    fn from(c: sc_protocol::Capabilities) -> Self {
        CapabilitiesInfo {
            media_sessions: c.media_sessions,
            active_app: c.active_app,
            key_injection: c.key_injection,
            text_input: c.text_input,
            app_launch: c.app_launch,
            artwork: c.artwork,
        }
    }
}

impl From<CapabilitiesInfo> for sc_protocol::Capabilities {
    fn from(c: CapabilitiesInfo) -> Self {
        sc_protocol::Capabilities {
            media_sessions: c.media_sessions,
            active_app: c.active_app,
            key_injection: c.key_injection,
            text_input: c.text_input,
            app_launch: c.app_launch,
            artwork: c.artwork,
        }
    }
}

/// Everything the phone knows about the TV right now.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TvStateInfo {
    pub device: Peer,
    pub capabilities: CapabilitiesInfo,
    pub sessions: Vec<MediaSessionInfo>,
    /// Id of the session to show by default.
    pub primary: Option<String>,
    pub volume: VolumeInfo,
}

impl From<TvState> for TvStateInfo {
    fn from(s: TvState) -> Self {
        TvStateInfo {
            device: s.device.into(),
            capabilities: s.capabilities.into(),
            sessions: s.media.sessions.into_iter().map(Into::into).collect(),
            primary: s.media.primary,
            volume: s.volume.into(),
        }
    }
}

// --------------------------------------------------------- command types

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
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

impl From<MediaAction> for sc_protocol::MediaAction {
    fn from(a: MediaAction) -> Self {
        match a {
            MediaAction::Play => sc_protocol::MediaAction::Play,
            MediaAction::Pause => sc_protocol::MediaAction::Pause,
            MediaAction::TogglePlayPause => sc_protocol::MediaAction::TogglePlayPause,
            MediaAction::Stop => sc_protocol::MediaAction::Stop,
            MediaAction::Next => sc_protocol::MediaAction::Next,
            MediaAction::Previous => sc_protocol::MediaAction::Previous,
            MediaAction::SeekTo { position_ms } => sc_protocol::MediaAction::SeekTo { position_ms },
            MediaAction::SeekBy { delta_ms } => sc_protocol::MediaAction::SeekBy { delta_ms },
        }
    }
}

impl From<sc_protocol::MediaAction> for MediaAction {
    fn from(a: sc_protocol::MediaAction) -> Self {
        match a {
            sc_protocol::MediaAction::Play => MediaAction::Play,
            sc_protocol::MediaAction::Pause => MediaAction::Pause,
            sc_protocol::MediaAction::TogglePlayPause => MediaAction::TogglePlayPause,
            sc_protocol::MediaAction::Stop => MediaAction::Stop,
            sc_protocol::MediaAction::Next => MediaAction::Next,
            sc_protocol::MediaAction::Previous => MediaAction::Previous,
            sc_protocol::MediaAction::SeekTo { position_ms } => MediaAction::SeekTo { position_ms },
            sc_protocol::MediaAction::SeekBy { delta_ms } => MediaAction::SeekBy { delta_ms },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum VolumeAction {
    Up,
    Down,
    Set { level: u16 },
    SetMute { muted: bool },
    ToggleMute,
}

impl From<VolumeAction> for sc_protocol::VolumeAction {
    fn from(a: VolumeAction) -> Self {
        match a {
            VolumeAction::Up => sc_protocol::VolumeAction::Up,
            VolumeAction::Down => sc_protocol::VolumeAction::Down,
            VolumeAction::Set { level } => sc_protocol::VolumeAction::Set { level },
            VolumeAction::SetMute { muted } => sc_protocol::VolumeAction::SetMute { muted },
            VolumeAction::ToggleMute => sc_protocol::VolumeAction::ToggleMute,
        }
    }
}

impl From<sc_protocol::VolumeAction> for VolumeAction {
    fn from(a: sc_protocol::VolumeAction) -> Self {
        match a {
            sc_protocol::VolumeAction::Up => VolumeAction::Up,
            sc_protocol::VolumeAction::Down => VolumeAction::Down,
            sc_protocol::VolumeAction::Set { level } => VolumeAction::Set { level },
            sc_protocol::VolumeAction::SetMute { muted } => VolumeAction::SetMute { muted },
            sc_protocol::VolumeAction::ToggleMute => VolumeAction::ToggleMute,
        }
    }
}

/// Outcome of a command, as reported by the TV.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum CommandStatus {
    Ok,
    Unsupported,
    NoActiveSession,
    /// For example `notification_access`: the user must enable something on the TV.
    PermissionMissing { permission: String },
    Failed { message: String },
}

impl From<sc_protocol::CommandStatus> for CommandStatus {
    fn from(s: sc_protocol::CommandStatus) -> Self {
        match s {
            sc_protocol::CommandStatus::Ok => CommandStatus::Ok,
            sc_protocol::CommandStatus::Unsupported => CommandStatus::Unsupported,
            sc_protocol::CommandStatus::NoActiveSession => CommandStatus::NoActiveSession,
            sc_protocol::CommandStatus::PermissionMissing { permission } => {
                CommandStatus::PermissionMissing { permission }
            }
            sc_protocol::CommandStatus::Failed { message } => CommandStatus::Failed { message },
        }
    }
}

impl From<CommandStatus> for sc_protocol::CommandStatus {
    fn from(s: CommandStatus) -> Self {
        match s {
            CommandStatus::Ok => sc_protocol::CommandStatus::Ok,
            CommandStatus::Unsupported => sc_protocol::CommandStatus::Unsupported,
            CommandStatus::NoActiveSession => sc_protocol::CommandStatus::NoActiveSession,
            CommandStatus::PermissionMissing { permission } => {
                sc_protocol::CommandStatus::PermissionMissing { permission }
            }
            CommandStatus::Failed { message } => sc_protocol::CommandStatus::Failed { message },
        }
    }
}

// ------------------------------------------------------------- controller

/// Implemented in Kotlin. Called from engine threads.
#[uniffi::export(with_foreign)]
pub trait ControllerListener: Send + Sync {
    fn on_connection_state(&self, state: ConnectionState);
    /// The TV's state changed (also called once right after connecting).
    fn on_tv_state(&self, state: TvStateInfo);
    /// A command failed on the TV (successful commands are not reported).
    fn on_command_result(&self, status: CommandStatus);
}

/// Keeps a copy of the TV's state by applying each event, and tells Kotlin about every change.
struct ControllerBridge {
    listener: Arc<dyn ControllerListener>,
    mirror: Mutex<Option<TvState>>,
}

impl ControllerBridge {
    fn new(listener: Arc<dyn ControllerListener>) -> Self {
        Self {
            listener,
            mirror: Mutex::new(None),
        }
    }
}

impl CoreControllerListener for ControllerBridge {
    fn on_connection_state(&self, state: CoreState) {
        if matches!(state, CoreState::Disconnected(_)) {
            *self.mirror.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        self.listener.on_connection_state(state.into());
    }

    fn on_event(&self, event: TvEvent) {
        if let TvEvent::CommandResult { status } = &event {
            if !matches!(status, sc_protocol::CommandStatus::Ok) {
                self.listener.on_command_result(status.clone().into());
            }
            return;
        }

        let snapshot = {
            let mut mirror = self.mirror.lock().unwrap_or_else(|e| e.into_inner());
            if let TvEvent::Snapshot { state } = &event {
                *mirror = Some((**state).clone());
            } else if let Some(current) = mirror.as_mut() {
                current.apply(&event);
            } else {
                // An update before the first snapshot: nothing to apply it to.
                return;
            }
            mirror.clone()
        };
        if let Some(state) = snapshot {
            self.listener.on_tv_state(state.into());
        }
    }
}

/// Phone side: connect to a TV and keep the connection alive.
#[derive(uniffi::Object)]
pub struct Controller {
    inner: CoreController,
}

#[uniffi::export]
impl Controller {
    #[uniffi::constructor]
    pub fn new(device: Peer, listener: Arc<dyn ControllerListener>) -> Arc<Self> {
        let inner = CoreController::new(
            runtime().handle(),
            device.into(),
            Arc::new(ControllerBridge::new(listener)),
            Timing::default(),
        );
        Arc::new(Self { inner })
    }

    /// Connect to a TV by IP address (or host name) and port. Replaces any current connection.
    pub fn connect(&self, host: String, port: u16) {
        self.inner.connect(host, port);
    }

    /// Disconnect and stop reconnecting.
    pub fn disconnect(&self) {
        self.inner.disconnect();
    }

    /// Call when the phone's network changed or came back, to retry without waiting.
    pub fn network_changed(&self) {
        self.inner.network_changed();
    }

    pub fn state(&self) -> ConnectionState {
        self.inner.state().into()
    }

    /// Control media playback. `session_id = None` targets the TV's primary session.
    pub fn send_media(&self, session_id: Option<String>, action: MediaAction) {
        self.inner.send(
            sc_protocol::Command::Media {
                session_id,
                action: action.into(),
            },
            false,
        );
    }

    pub fn send_volume(&self, action: VolumeAction) {
        self.inner.send(
            sc_protocol::Command::Volume {
                action: action.into(),
            },
            false,
        );
    }
}

// ------------------------------------------------------------------ agent

/// Implemented in Kotlin. Called from engine threads.
#[uniffi::export(with_foreign)]
pub trait AgentListener: Send + Sync {
    fn on_controller_connected(&self, controller: Peer);
    fn on_controller_disconnected(&self);
}

struct AgentBridge(Arc<dyn AgentListener>);

impl CoreAgentListener for AgentBridge {
    fn on_controller_connected(&self, controller: DeviceInfo) {
        self.0.on_controller_connected(controller.into());
    }

    fn on_controller_disconnected(&self) {
        self.0.on_controller_disconnected();
    }
}

/// Implemented in Kotlin: carries out commands on the TV. Called on a worker thread.
#[uniffi::export(with_foreign)]
pub trait PlatformHandler: Send + Sync {
    /// `session_id = None` means the primary session.
    fn media_action(&self, session_id: Option<String>, action: MediaAction) -> CommandStatus;
    fn volume_action(&self, action: VolumeAction) -> CommandStatus;
}

struct HandlerBridge(Arc<dyn PlatformHandler>);

impl CorePlatformHandler for HandlerBridge {
    fn media_action(
        &self,
        session_id: Option<String>,
        action: sc_protocol::MediaAction,
    ) -> sc_protocol::CommandStatus {
        self.0.media_action(session_id, action.into()).into()
    }

    fn volume_action(&self, action: sc_protocol::VolumeAction) -> sc_protocol::CommandStatus {
        self.0.volume_action(action.into()).into()
    }
}

/// TV side: listens for a phone and publishes the TV's state to it.
#[derive(uniffi::Object)]
pub struct Agent {
    inner: CoreAgent,
}

#[uniffi::export]
impl Agent {
    /// Start listening on `port` (0 = any free port).
    #[uniffi::constructor]
    pub fn new(
        device: Peer,
        port: u16,
        listener: Arc<dyn AgentListener>,
        handler: Arc<dyn PlatformHandler>,
    ) -> Result<Arc<Self>, EngineError> {
        let bind = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port);
        let inner = CoreAgent::start(
            runtime().handle(),
            bind,
            device.into(),
            Arc::new(AgentBridge(listener)),
            Arc::new(HandlerBridge(handler)),
            Timing::default(),
        )
        .map_err(|e| EngineError::Start(e.to_string()))?;
        Ok(Arc::new(Self { inner }))
    }

    /// The port actually bound.
    pub fn port(&self) -> u16 {
        self.inner.port()
    }

    pub fn stop(&self) {
        self.inner.stop();
    }

    /// Add or replace one media session.
    pub fn update_media_session(&self, session: MediaSessionInfo) {
        self.inner.update_media_session(session.into());
    }

    pub fn remove_media_session(&self, session_id: String) {
        self.inner.remove_media_session(&session_id);
    }

    pub fn set_primary_session(&self, session_id: Option<String>) {
        self.inner.set_primary_session(session_id);
    }

    /// Re-anchor a session's playback position.
    pub fn sync_position(&self, session_id: String, position_ms: u64, speed: f32) {
        self.inner.sync_position(&session_id, position_ms, speed);
    }

    pub fn update_volume(&self, volume: VolumeInfo) {
        self.inner.update_volume(volume.into());
    }

    pub fn update_capabilities(&self, capabilities: CapabilitiesInfo) {
        self.inner.update_capabilities(capabilities.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn version_mentions_protocol() {
        assert!(engine_version().contains("protocol v1"));
    }

    #[test]
    fn sample_ping_is_a_valid_envelope() {
        let parsed: Envelope = serde_json::from_str(&sample_ping_json()).expect("valid envelope");
        assert_eq!(parsed.body, Body::Ping(Heartbeat { ts_ms: 0 }));
    }

    #[test]
    fn states_convert_for_kotlin() {
        assert_eq!(
            ConnectionState::from(CoreState::initial()),
            ConnectionState::Disconnected {
                reason: DisconnectReason::Initial
            }
        );
        assert_eq!(
            ConnectionState::from(CoreState::Reconnecting {
                attempt: 3,
                next_in: Duration::from_millis(1500)
            }),
            ConnectionState::Reconnecting {
                attempt: 3,
                next_in_ms: 1500
            }
        );
        assert_eq!(
            DisconnectReason::from(CoreReason::Rejected(RejectReason::Busy)),
            DisconnectReason::Busy
        );
    }

    fn sample_info() -> MediaSessionInfo {
        MediaSessionInfo {
            id: "s1".to_string(),
            package_name: "com.example.player".to_string(),
            app_label: "Player".to_string(),
            playback: PlaybackState::Playing,
            title: Some("Song".to_string()),
            artist: Some("Artist".to_string()),
            album: None,
            duration_ms: Some(215_000),
            position_ms: 12_000,
            speed: 1.0,
            supported: vec![MediaActionKind::Play, MediaActionKind::Seek],
        }
    }

    #[test]
    fn media_session_survives_the_trip_through_the_protocol_type() {
        let info = sample_info();
        let protocol: sc_protocol::MediaSession = info.clone().into();
        assert_eq!(protocol.package, "com.example.player");
        assert_eq!(protocol.metadata.duration_ms, Some(215_000));
        assert_eq!(MediaSessionInfo::from(protocol), info);
    }

    #[test]
    fn actions_roundtrip() {
        let seek = MediaAction::SeekTo { position_ms: 5 };
        assert_eq!(MediaAction::from(sc_protocol::MediaAction::from(seek.clone())), seek);
        let volume = VolumeAction::Set { level: 4 };
        assert_eq!(VolumeAction::from(sc_protocol::VolumeAction::from(volume.clone())), volume);
        let status = CommandStatus::PermissionMissing {
            permission: "notification_access".to_string(),
        };
        assert_eq!(
            CommandStatus::from(sc_protocol::CommandStatus::from(status.clone())),
            status
        );
    }

    struct Recorder {
        states: Mutex<Vec<TvStateInfo>>,
        failures: Mutex<Vec<CommandStatus>>,
    }

    impl ControllerListener for Recorder {
        fn on_connection_state(&self, _state: ConnectionState) {}
        fn on_tv_state(&self, state: TvStateInfo) {
            self.states.lock().unwrap().push(state);
        }
        fn on_command_result(&self, status: CommandStatus) {
            self.failures.lock().unwrap().push(status);
        }
    }

    fn snapshot() -> TvState {
        TvState {
            device: DeviceInfo {
                device_id: "tv".to_string(),
                name: "TV".to_string(),
                model: None,
                os_version: "12".to_string(),
                app_version: "0.0.0".to_string(),
            },
            capabilities: sc_protocol::Capabilities::default(),
            media: sc_protocol::MediaState::default(),
            volume: sc_protocol::VolumeState {
                level: 1,
                max: 15,
                muted: false,
                fixed: false,
            },
            active_app: None,
            input_field: None,
        }
    }

    #[test]
    fn bridge_mirrors_state_and_forwards_failures() {
        let recorder = Arc::new(Recorder {
            states: Mutex::new(Vec::new()),
            failures: Mutex::new(Vec::new()),
        });
        let bridge = ControllerBridge::new(recorder.clone());

        // Events before the first snapshot are ignored.
        bridge.on_event(TvEvent::VolumeChanged {
            volume: sc_protocol::VolumeState {
                level: 9,
                max: 15,
                muted: false,
                fixed: false,
            },
        });
        assert!(recorder.states.lock().unwrap().is_empty());

        bridge.on_event(TvEvent::Snapshot {
            state: Box::new(snapshot()),
        });
        bridge.on_event(TvEvent::MediaSessionUpdated {
            session: Box::new(sc_protocol::MediaSession::from(sample_info())),
        });
        bridge.on_event(TvEvent::PositionSync {
            session_id: "s1".to_string(),
            position_ms: 30_000,
            speed: 1.0,
        });

        let states = recorder.states.lock().unwrap();
        assert_eq!(states.len(), 3);
        assert_eq!(states[2].sessions.len(), 1);
        assert_eq!(states[2].sessions[0].position_ms, 30_000);
        drop(states);

        bridge.on_event(TvEvent::CommandResult {
            status: sc_protocol::CommandStatus::Ok,
        });
        assert!(recorder.failures.lock().unwrap().is_empty());
        bridge.on_event(TvEvent::CommandResult {
            status: sc_protocol::CommandStatus::NoActiveSession,
        });
        assert_eq!(
            *recorder.failures.lock().unwrap(),
            vec![CommandStatus::NoActiveSession]
        );
    }
}
