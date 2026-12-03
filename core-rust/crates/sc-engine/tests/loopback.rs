//! End-to-end tests: a real `Controller` talking to a real `Agent` over loopback TCP.
//! Short timings (see `Timing::for_tests`) keep them fast.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sc_engine::{Agent, AgentListener, Controller, ControllerListener, PlatformHandler};
use sc_protocol::{
    AuthMode, Command, CommandStatus, DeviceInfo, MediaAction, MediaActionKind, MediaMetadata,
    MediaSession, PlaybackState, RejectReason, SystemAction, TvEvent, VolumeAction, VolumeState,
};
use sc_session::{
    controller_handshake, read_hello, send_hello_ack, spawn_link, ConnectionState,
    DisconnectReason, LinkConfig, LinkExit, SeqCounter, Timing,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Handle;

fn device(id: &str, name: &str) -> DeviceInfo {
    DeviceInfo {
        device_id: id.to_string(),
        name: name.to_string(),
        model: None,
        os_version: "test".to_string(),
        app_version: "0.0.0".to_string(),
    }
}

#[derive(Default)]
struct ControllerRecorder {
    states: Mutex<Vec<ConnectionState>>,
    events: Mutex<Vec<TvEvent>>,
}

impl ControllerListener for ControllerRecorder {
    fn on_connection_state(&self, state: ConnectionState) {
        self.states.lock().unwrap().push(state);
    }
    fn on_event(&self, event: TvEvent) {
        self.events.lock().unwrap().push(event);
    }
}

impl ControllerRecorder {
    fn states(&self) -> Vec<ConnectionState> {
        self.states.lock().unwrap().clone()
    }
    fn last_state(&self) -> Option<ConnectionState> {
        self.states.lock().unwrap().last().cloned()
    }
    fn saw_state(&self, wanted: impl Fn(&ConnectionState) -> bool) -> bool {
        self.states.lock().unwrap().iter().any(wanted)
    }
    fn saw_event(&self, wanted: impl Fn(&TvEvent) -> bool) -> bool {
        self.events.lock().unwrap().iter().any(wanted)
    }
}

#[derive(Default)]
struct AgentRecorder {
    connected: Mutex<Vec<String>>,
    disconnected: AtomicUsize,
}

impl AgentListener for AgentRecorder {
    fn on_controller_connected(&self, controller: DeviceInfo) {
        self.connected.lock().unwrap().push(controller.name);
    }
    fn on_controller_disconnected(&self) {
        self.disconnected.fetch_add(1, Ordering::SeqCst);
    }
}

impl AgentRecorder {
    fn connected(&self) -> Vec<String> {
        self.connected.lock().unwrap().clone()
    }
}

async fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    for _ in 0..500 {
        if condition() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timed out waiting for: {what}");
}

/// Records what the agent asked the platform to do.
#[derive(Default)]
struct TestHandler {
    media: Mutex<Vec<(Option<String>, MediaAction)>>,
    volume: Mutex<Vec<VolumeAction>>,
    media_result: Mutex<Option<CommandStatus>>,
}

impl PlatformHandler for TestHandler {
    fn media_action(&self, session_id: Option<String>, action: MediaAction) -> CommandStatus {
        self.media.lock().unwrap().push((session_id, action));
        self.media_result
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(CommandStatus::Ok)
    }

    fn volume_action(&self, action: VolumeAction) -> CommandStatus {
        self.volume.lock().unwrap().push(action);
        CommandStatus::Ok
    }
}

fn start_agent(
    port: u16,
    device: DeviceInfo,
    listener: Arc<AgentRecorder>,
) -> std::io::Result<Agent> {
    start_agent_with(port, device, listener, Arc::new(TestHandler::default()))
}

fn start_agent_with(
    port: u16,
    device: DeviceInfo,
    listener: Arc<AgentRecorder>,
    handler: Arc<TestHandler>,
) -> std::io::Result<Agent> {
    Agent::start(
        &Handle::current(),
        SocketAddr::from(([127, 0, 0, 1], port)),
        device,
        listener,
        handler,
        Timing::for_tests(),
    )
}

fn sample_session(id: &str) -> MediaSession {
    MediaSession {
        id: id.to_string(),
        package: "com.example.player".to_string(),
        app_label: "Player".to_string(),
        playback: PlaybackState::Playing,
        metadata: MediaMetadata {
            title: Some("Song".to_string()),
            artist: Some("Artist".to_string()),
            ..MediaMetadata::default()
        },
        position_ms: 1000,
        speed: 1.0,
        supported: vec![MediaActionKind::Play, MediaActionKind::Pause],
    }
}

fn new_controller(device: DeviceInfo, recorder: Arc<ControllerRecorder>) -> Controller {
    Controller::new(&Handle::current(), device, recorder, Timing::for_tests())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connects_receives_snapshot_and_answers_commands() {
    let agent_rec = Arc::new(AgentRecorder::default());
    let agent = start_agent(0, device("tv-1", "Living Room TV"), agent_rec.clone()).unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());

    controller.connect("127.0.0.1", agent.port());

    wait_until("connected", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;
    assert_eq!(
        rec.states(),
        vec![ConnectionState::Connecting, ConnectionState::Connected]
    );
    assert_eq!(controller.state(), ConnectionState::Connected);

    wait_until("snapshot with the TV's name", || {
        rec.saw_event(|e| matches!(e, TvEvent::Snapshot { state } if state.device.name == "Living Room TV"))
    })
    .await;
    wait_until("agent saw the phone", || {
        agent_rec.connected() == vec!["Pixel".to_string()]
    })
    .await;

    // Commands are not implemented yet: the agent must say so instead of staying silent.
    controller.send(
        Command::System {
            action: SystemAction::OpenSettings,
        },
        true,
    );
    wait_until("unsupported result", || {
        rec.saw_event(|e| {
            matches!(
                e,
                TvEvent::CommandResult {
                    status: CommandStatus::Unsupported
                }
            )
        })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnects_after_the_agent_restarts() {
    let agent_rec = Arc::new(AgentRecorder::default());
    let agent = start_agent(0, device("tv-1", "TV"), agent_rec.clone()).unwrap();
    let port = agent.port();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());

    controller.connect("127.0.0.1", port);
    wait_until("first connection", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    drop(agent);
    wait_until("reconnecting", || {
        rec.saw_state(|s| matches!(s, ConnectionState::Reconnecting { .. }))
    })
    .await;

    // The port may need a moment to be released.
    let mut restarted = None;
    for _ in 0..200 {
        match start_agent(port, device("tv-1", "TV"), agent_rec.clone()) {
            Ok(agent) => {
                restarted = Some(agent);
                break;
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    }
    let _restarted = restarted.expect("could not bind the port again");

    wait_until("connected again", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn silent_peer_is_detected_and_retried() {
    // A fake TV that completes the handshake and then never says another word.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut reader, mut writer) = sc_transport::split(stream);
        let timing = Timing::for_tests();
        let (_hello, seq) = read_hello(&mut reader, &timing).await.unwrap();
        send_hello_ack(
            &mut writer,
            &SeqCounter::new(),
            seq,
            &device("tv-x", "Silent TV"),
            true,
            AuthMode::Open,
            &timing,
        )
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_secs(60)).await;
        drop((reader, writer));
    });

    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", port);

    wait_until("connected", || {
        rec.saw_state(|s| *s == ConnectionState::Connected)
    })
    .await;
    wait_until("silence detected", || {
        rec.saw_state(|s| matches!(s, ConnectionState::Reconnecting { .. }))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn second_phone_is_turned_away_while_busy() {
    let agent_rec = Arc::new(AgentRecorder::default());
    let agent = start_agent(0, device("tv-1", "TV"), agent_rec.clone()).unwrap();

    let first = Arc::new(ControllerRecorder::default());
    let first_controller = new_controller(device("phone-1", "First"), first.clone());
    first_controller.connect("127.0.0.1", agent.port());
    wait_until("first connected", || {
        first.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    let second = Arc::new(ControllerRecorder::default());
    let second_controller = new_controller(device("phone-2", "Second"), second.clone());
    second_controller.connect("127.0.0.1", agent.port());
    wait_until("second rejected as busy", || {
        second.last_state()
            == Some(ConnectionState::Disconnected(DisconnectReason::Rejected(
                RejectReason::Busy,
            )))
    })
    .await;
    assert_eq!(first.last_state(), Some(ConnectionState::Connected));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn same_phone_replaces_its_stale_connection() {
    let agent_rec = Arc::new(AgentRecorder::default());
    let agent = start_agent(0, device("tv-1", "TV"), agent_rec.clone()).unwrap();
    let timing = Timing::for_tests();

    // An "old" connection from phone-1 that stays open and healthy (as after a Wi-Fi switch,
    // before the TV has noticed anything).
    let stream = TcpStream::connect(("127.0.0.1", agent.port())).await.unwrap();
    let (mut reader, mut writer) = sc_transport::split(stream);
    let seq = Arc::new(SeqCounter::new());
    let tv = controller_handshake(
        &mut reader,
        &mut writer,
        &seq,
        &device("phone-1", "Old connection"),
        &timing,
    )
    .await
    .unwrap();
    assert_eq!(tv.name, "TV");
    let old_link = spawn_link(
        &Handle::current(),
        reader,
        writer,
        seq,
        LinkConfig::controller(&timing),
    );

    // The same phone connects again: it must win, not get "busy".
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "New connection"), rec.clone());
    controller.connect("127.0.0.1", agent.port());
    wait_until("takeover", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;
    wait_until("agent saw both", || {
        agent_rec.connected() == vec!["Old connection".to_string(), "New connection".to_string()]
    })
    .await;

    // The TV told the old connection to go away.
    let exit = tokio::time::timeout(Duration::from_secs(3), old_link.done)
        .await
        .expect("the old link should end")
        .unwrap();
    assert_eq!(exit, LinkExit::RemoteBye("replaced".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_disconnect_stops_everything() {
    let agent_rec = Arc::new(AgentRecorder::default());
    let agent = start_agent(0, device("tv-1", "TV"), agent_rec.clone()).unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());

    controller.connect("127.0.0.1", agent.port());
    wait_until("connected", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    controller.disconnect();
    wait_until("disconnected by user", || {
        rec.last_state()
            == Some(ConnectionState::Disconnected(DisconnectReason::UserRequested))
    })
    .await;
    wait_until("agent noticed", || {
        agent_rec.disconnected.load(Ordering::SeqCst) == 1
    })
    .await;

    // No automatic reconnect afterwards.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        rec.last_state(),
        Some(ConnectionState::Disconnected(DisconnectReason::UserRequested))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn version_mismatch_is_fatal_and_not_retried() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (mut reader, mut writer) = sc_transport::split(stream);
        let timing = Timing::for_tests();
        let (_hello, seq) = read_hello(&mut reader, &timing).await.unwrap();
        send_hello_ack(
            &mut writer,
            &SeqCounter::new(),
            seq,
            &device("tv-old", "Old TV"),
            false,
            AuthMode::Rejected {
                reason: RejectReason::VersionMismatch,
            },
            &timing,
        )
        .await
        .unwrap();
    });

    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", port);

    wait_until("rejected", || {
        rec.last_state()
            == Some(ConnectionState::Disconnected(DisconnectReason::Rejected(
                RejectReason::VersionMismatch,
            )))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn media_command_reaches_the_platform_handler() {
    let handler = Arc::new(TestHandler::default());
    let agent = start_agent_with(
        0,
        device("tv-1", "TV"),
        Arc::new(AgentRecorder::default()),
        handler.clone(),
    )
    .unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", agent.port());
    wait_until("connected", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    controller.send(
        Command::Media {
            session_id: None,
            action: MediaAction::SeekTo { position_ms: 83_000 },
        },
        true,
    );

    wait_until("handler called", || handler.media.lock().unwrap().len() == 1).await;
    assert_eq!(
        handler.media.lock().unwrap()[0],
        (None, MediaAction::SeekTo { position_ms: 83_000 })
    );
    wait_until("ok result", || {
        rec.saw_event(|e| {
            matches!(
                e,
                TvEvent::CommandResult {
                    status: CommandStatus::Ok
                }
            )
        })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn platform_failures_are_reported_even_without_ack() {
    let handler = Arc::new(TestHandler::default());
    *handler.media_result.lock().unwrap() = Some(CommandStatus::PermissionMissing {
        permission: "notification_access".to_string(),
    });
    let agent = start_agent_with(
        0,
        device("tv-1", "TV"),
        Arc::new(AgentRecorder::default()),
        handler.clone(),
    )
    .unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", agent.port());
    wait_until("connected", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    controller.send(
        Command::Media {
            session_id: None,
            action: MediaAction::Play,
        },
        false,
    );

    wait_until("permission hint", || {
        rec.saw_event(|e| {
            matches!(
                e,
                TvEvent::CommandResult {
                    status: CommandStatus::PermissionMissing { .. }
                }
            )
        })
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn volume_command_reaches_the_platform_handler() {
    let handler = Arc::new(TestHandler::default());
    let agent = start_agent_with(
        0,
        device("tv-1", "TV"),
        Arc::new(AgentRecorder::default()),
        handler.clone(),
    )
    .unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", agent.port());
    wait_until("connected", || {
        rec.last_state() == Some(ConnectionState::Connected)
    })
    .await;

    controller.send(
        Command::Volume {
            action: VolumeAction::Set { level: 7 },
        },
        false,
    );

    wait_until("handler called", || handler.volume.lock().unwrap().len() == 1).await;
    assert_eq!(
        handler.volume.lock().unwrap()[0],
        VolumeAction::Set { level: 7 }
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn media_updates_reach_a_connected_controller() {
    let agent = start_agent(0, device("tv-1", "TV"), Arc::new(AgentRecorder::default())).unwrap();
    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", agent.port());
    wait_until("snapshot", || {
        rec.saw_event(|e| matches!(e, TvEvent::Snapshot { .. }))
    })
    .await;

    agent.update_media_session(sample_session("s1"));
    agent.set_primary_session(Some("s1".to_string()));
    agent.sync_position("s1", 5_000, 1.0);
    agent.update_volume(VolumeState {
        level: 4,
        max: 15,
        muted: false,
        fixed: false,
    });

    wait_until("session update", || {
        rec.saw_event(|e| matches!(e, TvEvent::MediaSessionUpdated { session } if session.id == "s1"))
    })
    .await;
    wait_until("primary", || {
        rec.saw_event(|e| {
            matches!(e, TvEvent::PrimarySessionChanged { session_id } if session_id.as_deref() == Some("s1"))
        })
    })
    .await;
    wait_until("position", || {
        rec.saw_event(|e| matches!(e, TvEvent::PositionSync { position_ms: 5_000, .. }))
    })
    .await;
    wait_until("volume", || {
        rec.saw_event(|e| matches!(e, TvEvent::VolumeChanged { volume } if volume.level == 4))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_controller_gets_the_current_media_in_its_snapshot() {
    let agent = start_agent(0, device("tv-1", "TV"), Arc::new(AgentRecorder::default())).unwrap();
    agent.update_media_session(sample_session("s1"));
    agent.set_primary_session(Some("s1".to_string()));

    let rec = Arc::new(ControllerRecorder::default());
    let controller = new_controller(device("phone-1", "Pixel"), rec.clone());
    controller.connect("127.0.0.1", agent.port());

    wait_until("snapshot with the session", || {
        rec.saw_event(|e| {
            matches!(e, TvEvent::Snapshot { state }
                if state.media.sessions.len() == 1 && state.media.primary.as_deref() == Some("s1"))
        })
    })
    .await;
}
