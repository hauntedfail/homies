//! `prompt.submit` request building, admission receipts, and turn-completion receipts.
//!
//! The gateway rejects unknown params keys, so only fields declared by the Hermes wire contract
//! are sent: the canonical (session-authority) shape carries `submission_id`, `input_id`,
//! `surface`, and `attachments`; the legacy shape carries `session_id`, `text`, and `profile`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::client::GatewayConnection;
use crate::error::{HermesError, Result};

/// Client surface reported on canonical submissions.
pub const DESKTOP_SURFACE: &str = "desktop";

/// One file the owner should attach to the submitted turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptAttachment {
    pub path: String,
    pub mime: String,
}

/// Inputs for one `prompt.submit` call.
#[derive(Debug, Clone, Copy, Default)]
pub struct PromptSubmitRequest<'a> {
    pub session_id: &'a str,
    pub text: &'a str,
    /// Client idempotency key; also sent as `input_id` on canonical gateways.
    pub submission_id: Option<&'a str>,
    pub profile: Option<&'a str>,
    pub attachments: &'a [PromptAttachment],
}

/// Build contract-conforming `prompt.submit` params for a canonical or legacy gateway.
pub fn build_prompt_submit_params(
    session_authority: bool,
    req: &PromptSubmitRequest<'_>,
) -> Result<Value> {
    let mut params = json!({
        "session_id": req.session_id,
        "text": req.text,
    });
    if session_authority {
        params["surface"] = Value::String(DESKTOP_SURFACE.to_string());
        if let Some(sub) = req.submission_id.map(str::trim).filter(|s| !s.is_empty()) {
            params["submission_id"] = Value::String(sub.to_string());
            params["input_id"] = Value::String(sub.to_string());
        }
        if !req.attachments.is_empty() {
            params["attachments"] = serde_json::to_value(req.attachments).map_err(|err| {
                HermesError::Protocol(format!("invalid prompt attachments: {err}"))
            })?;
        }
    } else if !req.attachments.is_empty() {
        return Err(HermesError::Protocol(
            "attachments need a gateway that is the session authority".to_string(),
        ));
    }
    if let Some(profile) = req.profile.map(str::trim).filter(|s| !s.is_empty()) {
        params["profile"] = Value::String(profile.to_string());
    }
    Ok(params)
}

/// Admission receipt parsed from a `prompt.submit` result (canonical or legacy).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptAdmission {
    pub admission_id: Option<String>,
    /// Canonical stored session id from `ref.session_id`.
    pub session_id: Option<String>,
    /// Admission FIFO sequence; not a transcript ordering key.
    pub sequence: Option<i64>,
    pub status: Option<String>,
    pub execution_generation: Option<i64>,
    /// Durable transcript row written for this input (legacy gateways, when already proven).
    pub user_row_id: Option<i64>,
    pub voice_stopped: bool,
}

impl PromptAdmission {
    pub fn from_value(value: &Value) -> Self {
        Self {
            admission_id: str_of(value.get("admission_id")),
            session_id: str_of(value.get("ref").and_then(|r| r.get("session_id"))),
            sequence: value.get("sequence").and_then(Value::as_i64),
            status: str_of(value.get("status")),
            execution_generation: value.get("execution_generation").and_then(Value::as_i64),
            user_row_id: value.get("user_row_id").and_then(Value::as_i64),
            voice_stopped: value
                .get("voice_stopped")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    }

    /// True when the gateway acknowledged the input in any recognizable way.
    pub fn is_acknowledged(&self) -> bool {
        self.admission_id.is_some() || self.sequence.is_some() || self.status.is_some()
    }
}

/// Durable identifiers a `message.complete` event carries for the finished turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnReceipt {
    /// Explicit message id on the event payload, when a gateway sends one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// Replay sequence of the event envelope; unique per session stream, not a transcript key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_seq: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission_id: Option<String>,
    /// Client submission the turn ran (`persisted_turn.submission_id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_row_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_row_id: Option<i64>,
}

impl TurnReceipt {
    /// Extract identifiers from a `message.complete` payload and its canonical event envelope.
    pub fn from_event(payload: &Value, envelope: Option<&Value>) -> Self {
        let turn = payload.get("persisted_turn");
        let pick = |key: &str| {
            payload
                .get(key)
                .or_else(|| envelope.and_then(|e| e.get(key)))
        };
        Self {
            message_id: id_of(payload.get("message_id")).or_else(|| id_of(payload.get("id"))),
            event_seq: envelope
                .and_then(|e| e.get("seq"))
                .or_else(|| payload.get("seq"))
                .and_then(Value::as_i64),
            admission_id: str_of(pick("admission_id")),
            submission_id: str_of(turn.and_then(|t| t.get("submission_id")))
                .or_else(|| str_of(payload.get("submission_id"))),
            user_row_id: turn
                .and_then(|t| t.get("user_row_id"))
                .and_then(Value::as_i64),
            assistant_row_id: turn
                .and_then(|t| t.get("final_assistant_row_id"))
                .and_then(Value::as_i64),
        }
    }
}

fn str_of(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn id_of(value: Option<&Value>) -> Option<String> {
    str_of(value).or_else(|| value.and_then(Value::as_i64).map(|n| n.to_string()))
}

impl GatewayConnection {
    /// Submit a user turn. Model and reasoning changes go through `config.set`, never here.
    pub async fn prompt_submit(&self, req: &PromptSubmitRequest<'_>) -> Result<Value> {
        let params = build_prompt_submit_params(self.is_session_authority(), req)?;
        self.call_rpc("prompt.submit", Some(params)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(attachments: &'a [PromptAttachment]) -> PromptSubmitRequest<'a> {
        PromptSubmitRequest {
            session_id: "s-1",
            text: "hello",
            submission_id: Some("sub-1"),
            profile: Some(" yumeko "),
            attachments,
        }
    }

    #[test]
    fn canonical_params_carry_idempotency_keys_and_attachments() {
        let files = [PromptAttachment {
            path: "/cache/a.png".into(),
            mime: "image/png".into(),
        }];
        let params = build_prompt_submit_params(true, &request(&files)).unwrap();
        assert_eq!(
            params,
            json!({
                "session_id": "s-1",
                "text": "hello",
                "surface": "desktop",
                "submission_id": "sub-1",
                "input_id": "sub-1",
                "attachments": [{"path": "/cache/a.png", "mime": "image/png"}],
                "profile": "yumeko",
            })
        );
    }

    #[test]
    fn legacy_params_stay_minimal_and_refuse_attachments() {
        let params = build_prompt_submit_params(false, &request(&[])).unwrap();
        assert_eq!(
            params,
            json!({"session_id": "s-1", "text": "hello", "profile": "yumeko"})
        );
        let files = [PromptAttachment {
            path: "/cache/a.png".into(),
            mime: "image/png".into(),
        }];
        assert!(build_prompt_submit_params(false, &request(&files)).is_err());
    }

    #[test]
    fn admission_parses_canonical_and_legacy_receipts() {
        let canonical = PromptAdmission::from_value(&json!({
            "admission_id": "adm-9",
            "ref": {"profile_id": "default", "session_id": "stored-1"},
            "sequence": 4,
            "status": "queued",
            "outcome": null,
            "authority_epoch": 2,
            "execution_generation": 7
        }));
        assert_eq!(canonical.admission_id.as_deref(), Some("adm-9"));
        assert_eq!(canonical.session_id.as_deref(), Some("stored-1"));
        assert_eq!(canonical.sequence, Some(4));
        assert_eq!(canonical.execution_generation, Some(7));
        assert!(canonical.is_acknowledged());

        let legacy =
            PromptAdmission::from_value(&json!({"status": "streaming", "user_row_id": 31}));
        assert_eq!(legacy.user_row_id, Some(31));
        assert!(legacy.is_acknowledged());
        assert!(!PromptAdmission::from_value(&json!({"voice_stopped": true})).is_acknowledged());
    }

    #[test]
    fn turn_receipt_reads_persisted_turn_and_envelope() {
        let payload = json!({
            "text": "done",
            "persisted_turn": {
                "row_ids": [40, 41, 42],
                "complete": true,
                "user_row_id": 40,
                "final_assistant_row_id": 42,
                "submission_id": "sub-1"
            }
        });
        let envelope = json!({"type": "message.complete", "seq": 88, "admission_id": "adm-9"});
        let receipt = TurnReceipt::from_event(&payload, Some(&envelope));
        assert_eq!(receipt.event_seq, Some(88));
        assert_eq!(receipt.admission_id.as_deref(), Some("adm-9"));
        assert_eq!(receipt.submission_id.as_deref(), Some("sub-1"));
        assert_eq!(receipt.user_row_id, Some(40));
        assert_eq!(receipt.assistant_row_id, Some(42));
        assert_eq!(receipt.message_id, None);

        let bare = TurnReceipt::from_event(&json!({"text": "x", "id": 5}), None);
        assert_eq!(bare.message_id.as_deref(), Some("5"));
        assert_eq!(bare.event_seq, None);
    }
}
