use serde::{Deserialize, Deserializer, Serialize};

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
    #[serde(deserialize_with = "deserialize_body")]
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

/// serde cannot decode an unknown adjacently tagged variant that carries a payload
/// (`{"t":"future","d":{...}}`): the unit variant `Unknown` refuses the map.
/// So decode normally first; on failure retry without the payload and accept the
/// result only if it is `Unknown`. Any other failure keeps the original error.
fn deserialize_body<'de, D>(deserializer: D) -> Result<Body, D::Error>
where
    D: Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    match serde_json::from_value::<Body>(value.clone()) {
        Ok(body) => Ok(body),
        Err(original) => {
            let mut without_payload = value;
            if let Some(object) = without_payload.as_object_mut() {
                object.remove("d");
            }
            match serde_json::from_value::<Body>(without_payload) {
                Ok(Body::Unknown) => Ok(Body::Unknown),
                _ => Err(serde::de::Error::custom(original)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_message_type_with_payload_is_tolerated() {
        let json = r#"{"v":1,"seq":9,"body":{"t":"something_from_the_future","d":{"x":1}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Unknown);
        assert!(!env.ack);
        assert_eq!(env.re, None);
    }

    #[test]
    fn unknown_message_type_without_payload_is_tolerated() {
        let json = r#"{"v":1,"seq":9,"body":{"t":"something_from_the_future"}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Unknown);
    }

    #[test]
    fn unknown_command_is_tolerated() {
        let json = r#"{"v":1,"seq":2,"body":{"t":"command","d":{"cmd":"teleport","x":1}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Command(Command::Unknown));
    }

    #[test]
    fn unknown_event_is_tolerated() {
        let json = r#"{"v":1,"seq":3,"body":{"t":"event","d":{"ev":"weather_report","temp":21}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Event(TvEvent::Unknown));
    }

    #[test]
    fn malformed_known_message_is_still_an_error() {
        let json = r#"{"v":1,"seq":1,"body":{"t":"ping","d":{"ts_ms":"not a number"}}}"#;
        assert!(serde_json::from_str::<Envelope>(json).is_err());
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let json =
            r#"{"v":1,"seq":1,"extra":true,"body":{"t":"ping","d":{"ts_ms":5,"new_field":"x"}}}"#;
        let env: Envelope = serde_json::from_str(json).expect("must parse");
        assert_eq!(env.body, Body::Ping(Heartbeat { ts_ms: 5 }));
    }

    #[test]
    fn builder_helpers() {
        let env = Envelope::new(3, Body::RequestSnapshot)
            .reply_to(2)
            .with_ack();
        assert_eq!(env.v, crate::PROTOCOL_VERSION);
        assert_eq!(env.re, Some(2));
        assert!(env.ack);
    }
}
