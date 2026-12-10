//! DTOs for the `conduit_push` Hermes plugin HTTP API (`/api/plugins/conduit_push/...`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::groups_rpc::{RoomAuthority, RoomEvent};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConduitCapabilities {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub plugin_version: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub features: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomsSetupState {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub blockers: Vec<String>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub api_server: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomsIdentity {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub words: Option<Vec<String>>,
    #[serde(default)]
    pub crypto: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConduitLink {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub words: Vec<String>,
    #[serde(default)]
    pub created_at: f64,
    #[serde(default)]
    pub plugin: Option<String>,
    #[serde(default)]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub own: Option<bool>,
    #[serde(default)]
    pub their_own: Option<bool>,
    #[serde(default)]
    pub own_link: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ConduitLinkInvite {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub expires_at: Option<f64>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinksResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub links: Vec<ConduitLink>,
    #[serde(default)]
    pub invites: Vec<ConduitLinkInvite>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CreateLinkInviteResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub invite: Option<ConduitLinkInvite>,
    #[serde(default)]
    pub words: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnBotEntry {
    pub profile: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub ready: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnBotsLinkEntry {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub bots: Vec<OwnBotEntry>,
    #[serde(default)]
    pub brings: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnBotsResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub links: HashMap<String, OwnBotsLinkEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DraftMemberInput {
    pub profile: String,
    pub handle: String,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomDraft {
    pub room_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub home_install_id: Option<String>,
    #[serde(default)]
    pub members: Vec<Value>,
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub copies: Value,
    #[serde(default)]
    pub started_in: Value,
    #[serde(default)]
    pub created_at: f64,
    #[serde(default)]
    pub started_at: Option<f64>,
    #[serde(default)]
    pub ended_at: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomInvite {
    pub room_id: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub joined: Vec<Value>,
    #[serde(default)]
    pub slots: Vec<Value>,
    #[serde(default)]
    pub profiles: Vec<Value>,
    #[serde(default)]
    pub just_me: bool,
    #[serde(default)]
    pub just_me_offered: bool,
    #[serde(default)]
    pub removed: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub expires_at: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomCopyState {
    #[serde(default)]
    pub ended: bool,
    #[serde(default)]
    pub working: bool,
    #[serde(default)]
    pub activity: Value,
    #[serde(default)]
    pub routes: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomCopy {
    pub room_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub members: Vec<Value>,
    #[serde(default)]
    pub yours: Vec<Value>,
    #[serde(default)]
    pub out: Vec<Value>,
    #[serde(default)]
    pub just_me: bool,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub started_at: Option<f64>,
    #[serde(default)]
    pub ended_at: Option<f64>,
    #[serde(default)]
    pub state: RoomCopyState,
    #[serde(default)]
    pub last_seq: i64,
    #[serde(default)]
    pub latest_seq: i64,
    #[serde(default)]
    pub updated_at: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomCopyLogResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub events: Vec<RoomEvent>,
    #[serde(default)]
    pub cursor: i64,
    #[serde(default)]
    pub latest_seq: i64,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub authority: RoomAuthority,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomApprovalItem {
    pub run_id: String,
    pub request_id: String,
    pub room_id: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub agent: String,
    #[serde(default)]
    pub session_key: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WaitingItemRaw {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub request_id: Option<String>,
    #[serde(default)]
    pub question_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    /// Every id the waiting chat goes by; `/waiting` lists these, not `session_id`.
    #[serde(default)]
    pub session_ids: Vec<String>,
    #[serde(default)]
    pub command_sha: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    /// The one-line description a "Needs you" row carries instead of a prompt.
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
    #[serde(default)]
    pub question: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub options: Vec<Value>,
    #[serde(default)]
    pub decision: Option<Value>,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WaitingResponse {
    #[serde(default)]
    pub ok: bool,
    /// Current Conduit shape: one row per chat that waits, newest first.
    #[serde(default)]
    pub waiting: Vec<WaitingItemRaw>,
    #[serde(default)]
    pub approvals: Vec<WaitingItemRaw>,
    #[serde(default)]
    pub clarify: Vec<WaitingItemRaw>,
    #[serde(default)]
    pub questions: Vec<WaitingItemRaw>,
    #[serde(default)]
    pub workstreams: Vec<WaitingItemRaw>,
}

#[cfg(test)]
mod waiting_shape_tests {
    use super::*;

    #[test]
    fn the_current_waiting_list_parses_rows_with_their_chat_ids() {
        let response: WaitingResponse = serde_json::from_value(serde_json::json!({
            "ok": true,
            "card_answers": true,
            "waiting": [
                {
                    "id": "abc",
                    "kind": "approval",
                    "session_ids": ["s1", "rt-1"],
                    "title": "Release prep",
                    "summary": "Run the migration?",
                    "questions": 0,
                    "at": 10.0,
                    "command_sha": "a".repeat(64)
                },
                {
                    "id": "def",
                    "kind": "question",
                    "session_ids": ["s2"],
                    "title": "Deploy",
                    "summary": "Which env?",
                    "questions": 2,
                    "at": 11.0,
                    "decision": {"kind": "clarify", "request_id": "push-a"}
                }
            ]
        }))
        .unwrap();

        assert_eq!(response.waiting.len(), 2);
        let approval = &response.waiting[0];
        assert_eq!(approval.kind.as_deref(), Some("approval"));
        assert_eq!(approval.session_ids, ["s1", "rt-1"]);
        assert_eq!(approval.summary.as_deref(), Some("Run the migration?"));
        assert!(approval
            .command_sha
            .as_deref()
            .is_some_and(|s| s.len() == 64));
        let question = &response.waiting[1];
        assert_eq!(question.decision.as_ref().unwrap()["request_id"], "push-a");
    }

    #[test]
    fn an_older_split_response_still_parses() {
        let response: WaitingResponse = serde_json::from_value(serde_json::json!({
            "ok": true,
            "approvals": [{"session_id": "s1", "prompt": "Approve?"}]
        }))
        .unwrap();
        assert!(response.waiting.is_empty());
        assert_eq!(response.approvals.len(), 1);
        assert_eq!(response.approvals[0].prompt.as_deref(), Some("Approve?"));
    }
}
