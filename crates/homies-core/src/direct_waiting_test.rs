//! Unit tests for WS `ServerRequest` and Conduit HTTP `/waiting` ingestion.

use serde_json::json;

use super::*;

fn endpoint() -> AgentEndpoint {
    AgentEndpoint::new("gw", "Gateway", "http://127.0.0.1")
}

#[test]
fn current_waiting_rows_become_answerable_cards() {
    let response: WaitingResponse = serde_json::from_value(json!({
        "ok": true,
        "waiting": [
            {
                "id": "abc",
                "kind": "approval",
                "session_ids": ["s1", "s2"],
                "title": "Release prep",
                "summary": "Run the migration?",
                "questions": 0,
                "at": 1000.0,
                "command_sha": "a".repeat(64)
            },
            {
                "id": "def",
                "kind": "question",
                "session_ids": ["s3"],
                "title": "Deploy",
                "summary": "Which env?",
                "questions": 2,
                "at": 1001.0,
                "decision": {
                    "kind": "clarify",
                    "request_id": "push-a",
                    "questions": [{
                        "qid": "q1",
                        "question": "Which env?",
                        "choices": ["staging", "prod"]
                    }]
                }
            }
        ]
    }))
    .unwrap();

    let mut out = Vec::new();
    collect_direct_waiting(&endpoint(), &response, &mut out);
    assert_eq!(out.len(), 2);

    let approval = out
        .iter()
        .find(|w| w.kind == WaitingItemKind::Approval)
        .expect("approval row");
    assert_eq!(approval.session_id.as_deref(), Some("s1"));
    assert_eq!(approval.title, "Release prep");
    assert_eq!(approval.detail, "Run the migration?");
    assert_eq!(approval.options, ["once", "deny"]);
    assert_eq!(approval.id, "direct:gw:abc");
    assert_eq!(
        approval.metadata[WAITING_TRANSPORT_KEY],
        WAITING_TRANSPORT_HTTP
    );

    let question = out
        .iter()
        .find(|w| w.kind == WaitingItemKind::Clarify)
        .expect("question row");
    assert_eq!(question.session_id.as_deref(), Some("s3"));
    assert_eq!(question.detail, "Which env?");
    assert_eq!(question.options, ["staging", "prod"]);
    assert_eq!(question.metadata["request_id"], "push-a");
    assert_eq!(question.metadata["question_id"], "q1");
    assert_eq!(question.id, "direct:gw:push-a");
}

#[test]
fn a_workstream_row_is_not_a_chat_answer() {
    let response: WaitingResponse = serde_json::from_value(json!({
        "waiting": [{
            "id": "work-1",
            "kind": "workstream",
            "session_ids": ["s1"],
            "title": "Job",
            "summary": "Approve the plan",
            "questions": 0,
            "at": 1.0
        }]
    }))
    .unwrap();
    let mut out = Vec::new();
    collect_direct_waiting(&endpoint(), &response, &mut out);
    assert!(out.is_empty());
}

#[test]
fn legacy_split_batches_still_parse() {
    let response: WaitingResponse = serde_json::from_value(json!({
        "ok": true,
        "approvals": [{
            "session_id": "s9",
            "prompt": "Approve the command?",
            "options": ["once", "deny"]
        }]
    }))
    .unwrap();
    let mut out = Vec::new();
    collect_direct_waiting(&endpoint(), &response, &mut out);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].session_id.as_deref(), Some("s9"));
    assert_eq!(out[0].detail, "Approve the command?");
    assert_eq!(out[0].id, "direct:gw:req");
}

#[test]
fn unnamed_waiting_rows_key_by_their_chat() {
    let response: WaitingResponse = serde_json::from_value(json!({
        "waiting": [
            { "kind": "approval", "session_ids": ["s1"], "title": "One" },
            { "kind": "approval", "session_ids": ["s2"], "title": "Two" }
        ]
    }))
    .unwrap();
    let mut out = Vec::new();
    collect_direct_waiting(&endpoint(), &response, &mut out);
    let ids: Vec<&str> = out.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["direct:gw:s1", "direct:gw:s2"]);
}

#[test]
fn server_requests_materialize_and_deduplicate_against_http_polling() {
    let live = vec![
        ServerPromptRequest {
            id: "srq-1".into(),
            kind: ServerPromptKind::Approval,
            prompt: "Run rm?".into(),
            options: Vec::new(),
            metadata: json!({"session_id": "s1", "prompt_id": "p-1", "command": "rm -rf /tmp/x"}),
        },
        ServerPromptRequest {
            id: "srq-2".into(),
            kind: ServerPromptKind::Sudo,
            prompt: "Password for sudo:".into(),
            options: Vec::new(),
            metadata: json!({"session_id": "s2"}),
        },
        ServerPromptRequest {
            id: "srq-3".into(),
            kind: ServerPromptKind::Secret,
            prompt: "API token:".into(),
            options: Vec::new(),
            metadata: json!({"session_id": "s3"}),
        },
    ];
    let http: WaitingResponse = serde_json::from_value(json!({
        "waiting": [{
            "id": "p-1",
            "kind": "approval",
            "session_ids": ["s1"],
            "summary": "Run rm?"
        }, {
            "id": "p-other",
            "kind": "question",
            "session_ids": ["s9"],
            "summary": "Which target?"
        }]
    }))
    .unwrap();

    let mut out = Vec::new();
    collect_ws_and_http_waiting(&endpoint(), &live, Some(&http), &mut out);
    assert_eq!(out.len(), 4);
    assert!(out.iter().any(|w| w.id == "direct:gw:p-other"));
    assert!(out
        .iter()
        .any(|w| w.id == "ws:gw:srq-1" && w.kind == WaitingItemKind::Approval));
    assert!(out
        .iter()
        .any(|w| w.id == "ws:gw:srq-2" && w.kind == WaitingItemKind::Sudo));
    assert!(out
        .iter()
        .any(|w| w.id == "ws:gw:srq-3" && w.kind == WaitingItemKind::Secret));

    let ws_card = out.iter().find(|w| w.id == "ws:gw:srq-1").unwrap();
    assert_eq!(
        ws_card.metadata[WAITING_TRANSPORT_KEY],
        WAITING_TRANSPORT_WS
    );
    assert!(matches_cancelled_request(ws_card, "gw", "srq-1"));
    assert!(matches_cancelled_request(ws_card, "gw", "p-1"));
    assert!(!matches_cancelled_request(ws_card, "other", "srq-1"));
}
