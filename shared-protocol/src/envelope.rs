use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::event::TvEvent;
use crate::session::{
    AuthResponse, AuthResult, Bye, ErrorBody, Heartbeat, Hello, HelloAck, PairChallenge,
    PairConfirm, PairResult, PairStart, RequestArtwork,
};

/// Every control frame carries exactly one envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    /// Protocol major version.
    pub v: u16,
    /// Sender-monotonic sequence number.
    pub seq: u64,
    /// `seq` of the message this one answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re: Option<u64>,
    /// Controller asks for a `command_result` even on success.
    #[serde(default)]
    pub ack: bool,
    pub body: Body,
}

impl Envelope {
    pub fn new(seq: u64, body: Body) -> Self {
        Self {
            v: crate::PROTOCOL_VERSION,
            seq,
            re: None,
            ack: false,
            body,
        }
    }

    pub fn reply_to(mut self, seq: u64) -> Self {
        self.re = Some(seq);
        self
    }

    pub fn with_ack(mut self) -> Self {
        self.ack = true;
        self
    }
}

/// Message body, adjacently tagged: `{ "t": "<type>", "d": { ... } }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "snake_case")]
pub enum Body {
    // Session
    Hello(Hello),
    HelloAck(HelloAck),
    PairStart(PairStart),
    PairChallenge(PairChallenge),
    PairConfirm(PairConfirm),
    PairResult(PairResult),
    AuthResponse(AuthResponse),
    AuthResult(AuthResult),
    Ping(Heartbeat),
    Pong(Heartbeat),
    Bye(Bye),
    Error(ErrorBody),
    // Controller -> Agent requests
    RequestSnapshot,
    RequestArtwork(RequestArtwork),
    RequestAppList,
    // Controller -> Agent commands
    Command(Command),
    // Agent -> Controller events
    Event(TvEvent),
    /// Message type from a newer protocol revision. Ignored by receivers.
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_message_type_is_tolerated() {
        let json = r#"{"v":1,"seq":9,"body":{"t":"something_from_the_future","d":{"x":1}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Unknown);
        assert!(!env.ack);
        assert_eq!(env.re, None);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json = r#"{"v":1,"seq":1,"extra":true,"body":{"t":"ping","d":{"ts_ms":5,"new_field":"x"}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Ping(Heartbeat { ts_ms: 5 }));
    }

    #[test]
    fn builder_helpers() {
        let env = Envelope::new(3, Body::RequestSnapshot).reply_to(2).with_ack();
        assert_eq!(env.v, crate::PROTOCOL_VERSION);
        assert_eq!(env.re, Some(2));
        assert!(env.ack);
    }
}
