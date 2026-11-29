//! Frame reading and writing over async byte streams.
//!
//! Generic over `AsyncRead` / `AsyncWrite`, so the same code runs over TCP in production
//! and over in-memory pipes in tests.

#![forbid(unsafe_code)]

use std::io;
use std::time::Duration;

use sc_protocol::frame::{self, Frame, FrameError};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("i/o error: {0}")]
    Io(#[from] io::Error),
    #[error("frame error: {0}")]
    Frame(#[from] FrameError),
    #[error("connection closed in the middle of a frame")]
    UnexpectedEof,
    #[error("timed out")]
    Timeout,
}

const READ_CHUNK: usize = 8 * 1024;

/// Reads frames from a byte stream. Keeps partial data between calls.
pub struct FrameReader<R> {
    reader: R,
    buf: Vec<u8>,
}

impl<R: AsyncRead + Unpin> FrameReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buf: Vec::with_capacity(READ_CHUNK),
        }
    }

    /// Next frame, or `Ok(None)` when the peer closed the stream between frames.
    ///
    /// Cancel-safe: dropping the future (for example inside `select!`) loses no data.
    pub async fn read_frame(&mut self) -> Result<Option<Frame>, TransportError> {
        loop {
            if let Some((frame, used)) = frame::decode(&self.buf)? {
                self.buf.drain(..used);
                return Ok(Some(frame));
            }
            let mut chunk = [0u8; READ_CHUNK];
            let n = self.reader.read(&mut chunk).await?;
            if n == 0 {
                return if self.buf.is_empty() {
                    Ok(None)
                } else {
                    Err(TransportError::UnexpectedEof)
                };
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}

/// Writes frames to a byte stream.
pub struct FrameWriter<W> {
    writer: W,
}

impl<W: AsyncWrite + Unpin> FrameWriter<W> {
    pub fn new(writer: W) -> Self {
        Self { writer }
    }

    pub async fn write_frame(&mut self, frame: &Frame) -> Result<(), TransportError> {
        let bytes = frame::encode(frame)?;
        self.writer.write_all(&bytes).await?;
        self.writer.flush().await?;
        Ok(())
    }

    /// Like [`write_frame`](Self::write_frame) but gives up after `limit`
    /// (a peer that stops reading must not stall the connection forever).
    pub async fn write_frame_timeout(
        &mut self,
        frame: &Frame,
        limit: Duration,
    ) -> Result<(), TransportError> {
        tokio::time::timeout(limit, self.write_frame(frame))
            .await
            .map_err(|_| TransportError::Timeout)?
    }

    /// Best-effort graceful shutdown of the write side.
    pub async fn shutdown(&mut self) {
        let _ = self.writer.shutdown().await;
    }
}

/// Open a TCP connection with a timeout and `TCP_NODELAY` set.
pub async fn connect(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<TcpStream, TransportError> {
    let stream = tokio::time::timeout(timeout, TcpStream::connect((host, port)))
        .await
        .map_err(|_| TransportError::Timeout)??;
    stream.set_nodelay(true)?;
    Ok(stream)
}

/// Split a TCP stream into a frame reader and a frame writer.
pub fn split(stream: TcpStream) -> (FrameReader<OwnedReadHalf>, FrameWriter<OwnedWriteHalf>) {
    let (read, write) = stream.into_split();
    (FrameReader::new(read), FrameWriter::new(write))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_protocol::{Body, Envelope, Heartbeat};
    use tokio::io::duplex;

    fn ping(seq: u64) -> Frame {
        Frame::Control(Box::new(Envelope::new(
            seq,
            Body::Ping(Heartbeat { ts_ms: seq }),
        )))
    }

    #[tokio::test]
    async fn frames_roundtrip_over_a_pipe() {
        let (a, b) = duplex(1024);
        let mut writer = FrameWriter::new(a);
        let mut reader = FrameReader::new(b);

        writer.write_frame(&ping(1)).await.unwrap();
        writer.write_frame(&ping(2)).await.unwrap();

        assert_eq!(reader.read_frame().await.unwrap(), Some(ping(1)));
        assert_eq!(reader.read_frame().await.unwrap(), Some(ping(2)));
    }

    #[tokio::test]
    async fn clean_close_between_frames_is_none() {
        let (a, b) = duplex(1024);
        let mut reader = FrameReader::new(b);
        drop(a);
        assert_eq!(reader.read_frame().await.unwrap(), None);
    }

    #[tokio::test]
    async fn close_in_the_middle_of_a_frame_is_an_error() {
        let (mut a, b) = duplex(1024);
        let mut reader = FrameReader::new(b);
        let bytes = frame::encode(&ping(1)).unwrap();
        a.write_all(&bytes[..bytes.len() - 1]).await.unwrap();
        drop(a);
        assert!(matches!(
            reader.read_frame().await,
            Err(TransportError::UnexpectedEof)
        ));
    }

    #[tokio::test]
    async fn byte_by_byte_delivery_works() {
        let (mut a, b) = duplex(1024);
        let mut reader = FrameReader::new(b);
        let bytes = frame::encode(&ping(7)).unwrap();

        let feeder = tokio::spawn(async move {
            for byte in bytes {
                a.write_all(&[byte]).await.unwrap();
                tokio::task::yield_now().await;
            }
            a
        });

        assert_eq!(reader.read_frame().await.unwrap(), Some(ping(7)));
        let _keep_alive = feeder.await.unwrap();
    }

    #[tokio::test]
    async fn oversized_length_prefix_is_a_frame_error() {
        let (mut a, b) = duplex(1024);
        let mut reader = FrameReader::new(b);
        a.write_all(&70_000u32.to_be_bytes()).await.unwrap();
        a.write_all(&[frame::KIND_CONTROL]).await.unwrap();
        assert!(matches!(
            reader.read_frame().await,
            Err(TransportError::Frame(_))
        ));
    }
}
