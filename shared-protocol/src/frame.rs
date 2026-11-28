//! Length-prefixed frame codec.
//!
//! ```text
//! | len: u32 BE | kind: u8 | payload (len - 1 bytes) |
//! ```
//!
//! `len` counts `kind` plus payload and may not exceed [`MAX_FRAME_LEN`].
//! `kind = 0x01` is a JSON [`Envelope`], `kind = 0x02` is a binary blob chunk.

use thiserror::Error;

use crate::envelope::Envelope;

pub const MAX_FRAME_LEN: usize = 64 * 1024;
pub const KIND_CONTROL: u8 = 0x01;
pub const KIND_BLOB: u8 = 0x02;

/// `blob_id[16] | offset u32 | total u32`
const BLOB_HEADER_LEN: usize = 16 + 4 + 4;
/// Largest data slice that fits one blob frame.
pub const MAX_BLOB_DATA_LEN: usize = MAX_FRAME_LEN - 1 - BLOB_HEADER_LEN;

#[derive(Debug, Clone, PartialEq)]
pub struct BlobChunk {
    /// First 16 bytes of SHA-256 of the full blob.
    pub blob_id: [u8; 16],
    pub offset: u32,
    pub total: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Control(Box<Envelope>),
    Blob(BlobChunk),
    /// Frame kind from a newer protocol revision; skipped by receivers.
    Unknown {
        kind: u8,
    },
}

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("frame too large: {0} bytes (max 65536)")]
    TooLarge(usize),
    #[error("empty frame")]
    Empty,
    #[error("malformed blob chunk")]
    MalformedBlob,
    #[error("invalid control frame: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unknown frames cannot be encoded")]
    CannotEncodeUnknown,
}

/// Encode one frame, including the length prefix.
pub fn encode(frame: &Frame) -> Result<Vec<u8>, FrameError> {
    let (kind, payload): (u8, Vec<u8>) = match frame {
        Frame::Control(env) => (KIND_CONTROL, serde_json::to_vec(&**env)?),
        Frame::Blob(chunk) => {
            let mut p = Vec::with_capacity(BLOB_HEADER_LEN + chunk.data.len());
            p.extend_from_slice(&chunk.blob_id);
            p.extend_from_slice(&chunk.offset.to_be_bytes());
            p.extend_from_slice(&chunk.total.to_be_bytes());
            p.extend_from_slice(&chunk.data);
            (KIND_BLOB, p)
        }
        Frame::Unknown { .. } => return Err(FrameError::CannotEncodeUnknown),
    };

    let len = payload.len() + 1;
    if len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(len));
    }

    let mut out = Vec::with_capacity(4 + len);
    out.extend_from_slice(&(len as u32).to_be_bytes());
    out.push(kind);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Try to decode one frame from the start of `buf`.
///
/// * `Ok(Some((frame, consumed)))`: a full frame was read; drop `consumed` bytes.
/// * `Ok(None)`: not enough bytes yet; read more and call again.
/// * `Err(_)`: the stream is corrupt; close the connection.
pub fn decode(buf: &[u8]) -> Result<Option<(Frame, usize)>, FrameError> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if len == 0 {
        return Err(FrameError::Empty);
    }
    if len > MAX_FRAME_LEN {
        return Err(FrameError::TooLarge(len));
    }
    let total = 4 + len;
    if buf.len() < total {
        return Ok(None);
    }

    let kind = buf[4];
    let payload = &buf[5..total];
    let frame = match kind {
        KIND_CONTROL => Frame::Control(Box::new(serde_json::from_slice(payload)?)),
        KIND_BLOB => {
            if payload.len() < BLOB_HEADER_LEN {
                return Err(FrameError::MalformedBlob);
            }
            let mut blob_id = [0u8; 16];
            blob_id.copy_from_slice(&payload[..16]);
            let offset = u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
            let blob_total =
                u32::from_be_bytes([payload[20], payload[21], payload[22], payload[23]]);
            Frame::Blob(BlobChunk {
                blob_id,
                offset,
                total: blob_total,
                data: payload[BLOB_HEADER_LEN..].to_vec(),
            })
        }
        other => Frame::Unknown { kind: other },
    };
    Ok(Some((frame, total)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::Body;
    use crate::session::Heartbeat;

    fn ping_frame(seq: u64) -> Frame {
        Frame::Control(Box::new(Envelope::new(
            seq,
            Body::Ping(Heartbeat { ts_ms: 42 }),
        )))
    }

    #[test]
    fn control_roundtrip() {
        let frame = ping_frame(7);
        let bytes = encode(&frame).unwrap();
        let (decoded, used) = decode(&bytes).unwrap().unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(decoded, frame);
    }

    #[test]
    fn blob_roundtrip() {
        let frame = Frame::Blob(BlobChunk {
            blob_id: [9; 16],
            offset: 1024,
            total: 4096,
            data: vec![1, 2, 3, 4, 5],
        });
        let bytes = encode(&frame).unwrap();
        let (decoded, used) = decode(&bytes).unwrap().unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(decoded, frame);
    }

    #[test]
    fn partial_input_asks_for_more() {
        let bytes = encode(&ping_frame(1)).unwrap();
        for cut in 0..bytes.len() {
            assert!(decode(&bytes[..cut]).unwrap().is_none(), "cut at {cut}");
        }
    }

    #[test]
    fn two_frames_back_to_back() {
        let mut bytes = encode(&ping_frame(1)).unwrap();
        bytes.extend(encode(&ping_frame(2)).unwrap());

        let (first, used) = decode(&bytes).unwrap().unwrap();
        assert_eq!(first, ping_frame(1));
        let (second, used2) = decode(&bytes[used..]).unwrap().unwrap();
        assert_eq!(second, ping_frame(2));
        assert_eq!(used + used2, bytes.len());
    }

    #[test]
    fn oversized_length_is_rejected() {
        let mut bytes = ((MAX_FRAME_LEN + 1) as u32).to_be_bytes().to_vec();
        bytes.push(KIND_CONTROL);
        assert!(matches!(decode(&bytes), Err(FrameError::TooLarge(_))));
    }

    #[test]
    fn oversized_blob_is_rejected_on_encode() {
        let frame = Frame::Blob(BlobChunk {
            blob_id: [0; 16],
            offset: 0,
            total: 0,
            data: vec![0; MAX_BLOB_DATA_LEN + 1],
        });
        assert!(matches!(encode(&frame), Err(FrameError::TooLarge(_))));
    }

    #[test]
    fn max_size_blob_fits() {
        let frame = Frame::Blob(BlobChunk {
            blob_id: [0; 16],
            offset: 0,
            total: MAX_BLOB_DATA_LEN as u32,
            data: vec![0; MAX_BLOB_DATA_LEN],
        });
        let bytes = encode(&frame).unwrap();
        assert_eq!(bytes.len(), 4 + MAX_FRAME_LEN);
    }

    #[test]
    fn zero_length_is_rejected() {
        let bytes = 0u32.to_be_bytes();
        assert!(matches!(decode(&bytes), Err(FrameError::Empty)));
    }

    #[test]
    fn unknown_kind_is_skipped_not_fatal() {
        let bytes = [0, 0, 0, 3, 0x7f, 0xaa, 0xbb];
        let (frame, used) = decode(&bytes).unwrap().unwrap();
        assert_eq!(frame, Frame::Unknown { kind: 0x7f });
        assert_eq!(used, bytes.len());
    }

    #[test]
    fn truncated_blob_header_is_malformed() {
        let bytes = [0, 0, 0, 3, KIND_BLOB, 1, 2];
        assert!(matches!(decode(&bytes), Err(FrameError::MalformedBlob)));
    }
}
