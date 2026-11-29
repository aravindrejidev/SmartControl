//! A running connection after the handshake.
//!
//! One task per connection owns both halves of the stream and does four things:
//! reads frames, writes queued messages, sends heartbeats (controller side) and
//! watches for silence. Everything above talks to it through a [`LinkHandle`] and an
//! `incoming` channel, so no caller ever blocks on the network.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sc_protocol::frame::Frame;
use sc_protocol::{Body, Bye, Envelope, Heartbeat};
use sc_transport::{FrameReader, FrameWriter, TransportError};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::{interval_at, sleep_until, Instant, MissedTickBehavior};

use crate::timing::Timing;

/// Hands out sequence numbers 1, 2, 3, ... for one connection.
#[derive(Debug, Default)]
pub struct SeqCounter(AtomicU64);

impl SeqCounter {
    pub fn new() -> Self {
        Self(AtomicU64::new(0))
    }

    pub fn next_seq(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LinkConfig {
    /// Controller side pings; the agent side only answers.
    pub send_pings: bool,
    pub ping_interval: Duration,
    /// No frame for this long ends the link with [`LinkExit::Timeout`].
    pub dead_after: Duration,
    /// A single write may not take longer than this.
    pub write_timeout: Duration,
}

impl LinkConfig {
    pub fn controller(timing: &Timing) -> Self {
        Self {
            send_pings: true,
            ping_interval: timing.ping_interval,
            dead_after: timing.dead_after,
            write_timeout: timing.dead_after,
        }
    }

    pub fn agent(timing: &Timing) -> Self {
        Self {
            send_pings: false,
            ..Self::controller(timing)
        }
    }
}

/// Why a link ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkExit {
    /// We closed it (or every handle was dropped).
    LocalClose,
    /// The peer sent `bye`.
    RemoteBye(String),
    /// The peer closed the connection cleanly.
    PeerClosed,
    /// Nothing received for `dead_after`.
    Timeout,
    Io(String),
    Protocol(String),
}

#[derive(Debug, Error)]
#[error("the connection is closed or its queue is full")]
pub struct LinkClosed;

enum LinkCmd {
    Send(Envelope),
    Close(String),
}

/// What to do with a received control message.
enum Action {
    Pong(u64),
    Ignore,
    Bye(String),
    Forward,
}

/// Cheap, cloneable way to talk to a running link.
#[derive(Clone)]
pub struct LinkHandle {
    tx: mpsc::Sender<LinkCmd>,
    seq: Arc<SeqCounter>,
}

impl LinkHandle {
    /// Queue a message. Returns the `seq` it will carry.
    pub async fn send(
        &self,
        body: Body,
        re: Option<u64>,
        ack: bool,
    ) -> Result<u64, LinkClosed> {
        let envelope = self.envelope(body, re, ack);
        let seq = envelope.seq;
        self.tx
            .send(LinkCmd::Send(envelope))
            .await
            .map_err(|_| LinkClosed)?;
        Ok(seq)
    }

    /// Non-async variant for callers that must not wait; fails if the queue is full.
    pub fn try_send(&self, body: Body, re: Option<u64>, ack: bool) -> Result<u64, LinkClosed> {
        let envelope = self.envelope(body, re, ack);
        let seq = envelope.seq;
        self.tx
            .try_send(LinkCmd::Send(envelope))
            .map_err(|_| LinkClosed)?;
        Ok(seq)
    }

    /// Ask the link to say `bye` and stop. Safe to call more than once.
    pub fn close(&self, reason: &str) {
        let _ = self.tx.try_send(LinkCmd::Close(reason.to_string()));
    }

    fn envelope(&self, body: Body, re: Option<u64>, ack: bool) -> Envelope {
        let mut envelope = Envelope::new(self.seq.next_seq(), body);
        envelope.re = re;
        envelope.ack = ack;
        envelope
    }
}

/// Everything the owner of a link needs.
pub struct LinkParts {
    pub handle: LinkHandle,
    /// Messages from the peer, except heartbeats and `bye` which the link handles itself.
    pub incoming: mpsc::Receiver<Envelope>,
    /// Resolves when the link has ended.
    pub done: JoinHandle<LinkExit>,
}

/// Start the link task on `rt`.
pub fn spawn_link<R, W>(
    rt: &Handle,
    reader: FrameReader<R>,
    writer: FrameWriter<W>,
    seq: Arc<SeqCounter>,
    config: LinkConfig,
) -> LinkParts
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin + Send + 'static,
{
    let (cmd_tx, cmd_rx) = mpsc::channel(256);
    let (in_tx, in_rx) = mpsc::channel(256);
    let handle = LinkHandle {
        tx: cmd_tx,
        seq: seq.clone(),
    };
    let done = rt.spawn(run_link(reader, writer, seq, config, cmd_rx, in_tx));
    LinkParts {
        handle,
        incoming: in_rx,
        done,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn exit_from(error: TransportError) -> LinkExit {
    match error {
        TransportError::Timeout => LinkExit::Timeout,
        TransportError::Frame(e) => LinkExit::Protocol(e.to_string()),
        other => LinkExit::Io(other.to_string()),
    }
}

async fn write<W: AsyncWrite + Unpin>(
    writer: &mut FrameWriter<W>,
    envelope: Envelope,
    limit: Duration,
) -> Result<(), TransportError> {
    writer
        .write_frame_timeout(&Frame::Control(Box::new(envelope)), limit)
        .await
}

async fn farewell<W: AsyncWrite + Unpin>(
    writer: &mut FrameWriter<W>,
    seq: &SeqCounter,
    reason: String,
) {
    let bye = Envelope::new(seq.next_seq(), Body::Bye(Bye { reason }));
    let _ = write(writer, bye, Duration::from_millis(500)).await;
    writer.shutdown().await;
}

async fn run_link<R, W>(
    mut reader: FrameReader<R>,
    mut writer: FrameWriter<W>,
    seq: Arc<SeqCounter>,
    config: LinkConfig,
    mut commands: mpsc::Receiver<LinkCmd>,
    incoming: mpsc::Sender<Envelope>,
) -> LinkExit
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut last_rx = Instant::now();
    let mut pings = interval_at(Instant::now() + config.ping_interval, config.ping_interval);
    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        let dead_at = last_rx + config.dead_after;
        tokio::select! {
            frame = reader.read_frame() => match frame {
                Ok(Some(Frame::Control(env))) => {
                    last_rx = Instant::now();
                    // Decide first, so no borrow of `env` is alive when we move it.
                    let action = match &env.body {
                        Body::Ping(hb) => Action::Pong(hb.ts_ms),
                        Body::Pong(_) => Action::Ignore,
                        Body::Bye(bye) => Action::Bye(bye.reason.clone()),
                        _ => Action::Forward,
                    };
                    match action {
                        Action::Pong(ts_ms) => {
                            let pong = Envelope::new(seq.next_seq(), Body::Pong(Heartbeat { ts_ms }))
                                .reply_to(env.seq);
                            if let Err(e) = write(&mut writer, pong, config.write_timeout).await {
                                return exit_from(e);
                            }
                        }
                        Action::Ignore => {}
                        Action::Bye(reason) => return LinkExit::RemoteBye(reason),
                        Action::Forward => {
                            if incoming.send(*env).await.is_err() {
                                return LinkExit::LocalClose;
                            }
                        }
                    }
                }
                // Blob chunks and unknown frame kinds still prove the peer is alive.
                Ok(Some(_)) => last_rx = Instant::now(),
                Ok(None) => return LinkExit::PeerClosed,
                Err(e) => return exit_from(e),
            },

            command = commands.recv() => match command {
                Some(LinkCmd::Send(env)) => {
                    if let Err(e) = write(&mut writer, env, config.write_timeout).await {
                        return exit_from(e);
                    }
                }
                Some(LinkCmd::Close(reason)) => {
                    farewell(&mut writer, &seq, reason).await;
                    return LinkExit::LocalClose;
                }
                None => {
                    farewell(&mut writer, &seq, "closed".to_string()).await;
                    return LinkExit::LocalClose;
                }
            },

            _ = pings.tick(), if config.send_pings => {
                let ping = Envelope::new(seq.next_seq(), Body::Ping(Heartbeat { ts_ms: now_ms() }));
                if let Err(e) = write(&mut writer, ping, config.write_timeout).await {
                    return exit_from(e);
                }
            }

            _ = sleep_until(dead_at) => return LinkExit::Timeout,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    fn config(send_pings: bool) -> LinkConfig {
        LinkConfig {
            send_pings,
            ..LinkConfig::controller(&Timing::for_tests())
        }
    }

    fn pair(rt: &Handle, a_pings: bool, b_pings: bool) -> (LinkParts, LinkParts) {
        let (a_io, b_io) = duplex(64 * 1024);
        let (a_r, a_w) = tokio::io::split(a_io);
        let (b_r, b_w) = tokio::io::split(b_io);
        let a = spawn_link(
            rt,
            FrameReader::new(a_r),
            FrameWriter::new(a_w),
            Arc::new(SeqCounter::new()),
            config(a_pings),
        );
        let b = spawn_link(
            rt,
            FrameReader::new(b_r),
            FrameWriter::new(b_w),
            Arc::new(SeqCounter::new()),
            config(b_pings),
        );
        (a, b)
    }

    async fn within<T>(fut: impl std::future::Future<Output = T>) -> T {
        tokio::time::timeout(Duration::from_secs(3), fut)
            .await
            .expect("timed out")
    }

    #[tokio::test]
    async fn messages_flow_and_carry_sequence_numbers() {
        let (a, mut b) = pair(&Handle::current(), true, false);
        let seq = a.handle.send(Body::RequestSnapshot, None, true).await.unwrap();
        assert_eq!(seq, 1);

        let received = within(b.incoming.recv()).await.expect("message");
        assert_eq!(received.body, Body::RequestSnapshot);
        assert_eq!(received.seq, 1);
        assert!(received.ack);
    }

    #[tokio::test]
    async fn heartbeats_keep_an_idle_link_alive() {
        let (a, b) = pair(&Handle::current(), true, false);
        let dead_after = Timing::for_tests().dead_after;
        tokio::time::sleep(dead_after * 3).await;
        assert!(!a.done.is_finished(), "controller side died while idle");
        assert!(!b.done.is_finished(), "agent side died while idle");
    }

    #[tokio::test]
    async fn silent_peer_is_detected() {
        // The other end of the pipe exists but nobody reads or answers.
        let (a_io, _b_io) = duplex(64 * 1024);
        let (a_r, a_w) = tokio::io::split(a_io);
        let a = spawn_link(
            &Handle::current(),
            FrameReader::new(a_r),
            FrameWriter::new(a_w),
            Arc::new(SeqCounter::new()),
            config(true),
        );
        let exit = within(a.done).await.unwrap();
        assert_eq!(exit, LinkExit::Timeout);
    }

    #[tokio::test]
    async fn close_says_bye() {
        let (a, b) = pair(&Handle::current(), true, false);
        a.handle.close("test_done");
        assert_eq!(within(a.done).await.unwrap(), LinkExit::LocalClose);
        assert_eq!(
            within(b.done).await.unwrap(),
            LinkExit::RemoteBye("test_done".to_string())
        );
    }
}
