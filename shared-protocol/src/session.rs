//! Session-level messages: handshake, pairing, authentication, keep-alive.

use serde::{Deserialize, Serialize};

use crate::state::DeviceInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Controller,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub min_version: u16,
    pub max_version: u16,
    pub device: DeviceInfo,
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    VersionMismatch,
    Revoked,
    Busy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum AuthMode {
    /// No authentication. Development builds only; removed once pairing lands (Step 4).
    Open,
    PairingRequired,
    Challenge {
        #[serde(with = "crate::hex_bytes")]
        nonce: Vec<u8>,
    },
    Rejected {
        reason: RejectReason,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelloAck {
    pub accepted: bool,
    pub version: u16,
    pub device: DeviceInfo,
    pub auth: AuthMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairStart {
    #[serde(with = "crate::hex_bytes")]
    pub spake_msg: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairChallenge {
    #[serde(with = "crate::hex_bytes")]
    pub spake_msg: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairConfirm {
    #[serde(with = "crate::hex_bytes")]
    pub mac: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairResult {
    pub ok: bool,
    #[serde(default, with = "crate::hex_bytes")]
    pub mac: Vec<u8>,
    #[serde(default, with = "crate::hex_bytes")]
    pub sealed_token: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthResponse {
    #[serde(with = "crate::hex_bytes")]
    pub hmac: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthResult {
    pub ok: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Payload of both `ping` and `pong`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Heartbeat {
    pub ts_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bye {
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestArtwork {
    pub id: String,
}
