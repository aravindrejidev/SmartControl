//! `hello` / `hello_ack` exchange.
//!
//! Step 2 supports only `AuthMode::Open` (no pairing yet).

use std::time::Duration;

use sc_protocol::frame::Frame;
use sc_protocol::{
    AuthMode, Body, DeviceInfo, Envelope, Hello, HelloAck, RejectReason, Role, PROTOCOL_VERSION,
};
use sc_transport::{FrameReader, FrameWriter, TransportError};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::link::SeqCounter;
use crate::timing::Timing;

#[derive(Debug, Error)]
pub enum HandshakeError {
    #[error("transport: {0}")]
    Transport(#[from] TransportError),
    #[error("handshake timed out")]
    Timeout,
    #[error("connection closed during handshake")]
    Closed,
    #[error("rejected by peer: {0:?}")]
    Rejected(RejectReason),
    #[error("protocol error: {0}")]
    Protocol(String),
}

/// Next control envelope; non-control frames are skipped.
async fn read_control<R: AsyncRead + Unpin>(
    reader: &mut FrameReader<R>,
    limit: Duration,
) -> Result<Envelope, HandshakeError> {
    loop {
        let frame = tokio::time::timeout(limit, reader.read_frame())
            .await
            .map_err(|_| HandshakeError::Timeout)??;
        match frame {
            None => return Err(HandshakeError::Closed),
            Some(Frame::Control(env)) => return Ok(*env),
            Some(_) => continue,
        }
    }
}

/// Controller side: send `hello`, wait for `hello_ack`. Returns the TV's device info.
pub async fn controller_handshake<R, W>(
    reader: &mut FrameReader<R>,
    writer: &mut FrameWriter<W>,
    seq: &SeqCounter,
    device: &DeviceInfo,
    timing: &Timing,
) -> Result<DeviceInfo, HandshakeError>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let hello = Envelope::new(
        seq.next_seq(),
        Body::Hello(Hello {
            min_version: PROTOCOL_VERSION,
            max_version: PROTOCOL_VERSION,
            device: device.clone(),
            role: Role::Controller,
        }),
    );
    writer
        .write_frame_timeout(&Frame::Control(Box::new(hello)), timing.handshake_timeout)
        .await?;

    let reply = read_control(reader, timing.handshake_timeout).await?;
    let ack = match reply.body {
        Body::HelloAck(ack) => ack,
        Body::Error(e) => {
            return Err(HandshakeError::Protocol(format!("{}: {}", e.code, e.message)))
        }
        _ => return Err(HandshakeError::Protocol("expected hello_ack".into())),
    };

    if let AuthMode::Rejected { reason } = ack.auth {
        return Err(HandshakeError::Rejected(reason));
    }
    if !ack.accepted {
        return Err(HandshakeError::Protocol(
            "the TV did not accept the connection".into(),
        ));
    }
    if ack.version != PROTOCOL_VERSION {
        return Err(HandshakeError::Protocol(format!(
            "unsupported protocol version {}",
            ack.version
        )));
    }
    match ack.auth {
        AuthMode::Open => Ok(ack.device),
        _ => Err(HandshakeError::Protocol(
            "the TV requires pairing, which this build does not support yet".into(),
        )),
    }
}

/// Agent side: read the controller's `hello`. Returns it with its `seq` (for the reply's `re`).
pub async fn read_hello<R: AsyncRead + Unpin>(
    reader: &mut FrameReader<R>,
    timing: &Timing,
) -> Result<(Hello, u64), HandshakeError> {
    let env = read_control(reader, timing.handshake_timeout).await?;
    match env.body {
        Body::Hello(hello) => Ok((hello, env.seq)),
        _ => Err(HandshakeError::Protocol("expected hello".into())),
    }
}

/// True if our protocol version lies in the range the controller offered.
pub fn supports_version(hello: &Hello) -> bool {
    hello.min_version <= PROTOCOL_VERSION && PROTOCOL_VERSION <= hello.max_version
}

/// Agent side: answer a `hello`.
pub async fn send_hello_ack<W: AsyncWrite + Unpin>(
    writer: &mut FrameWriter<W>,
    seq: &SeqCounter,
    re: u64,
    agent: &DeviceInfo,
    accepted: bool,
    auth: AuthMode,
    timing: &Timing,
) -> Result<(), HandshakeError> {
    let ack = Envelope::new(
        seq.next_seq(),
        Body::HelloAck(HelloAck {
            accepted,
            version: PROTOCOL_VERSION,
            device: agent.clone(),
            auth,
        }),
    )
    .reply_to(re);
    writer
        .write_frame_timeout(&Frame::Control(Box::new(ack)), timing.handshake_timeout)
        .await?;
    Ok(())
}
