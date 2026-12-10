//! Unit tests for idempotent message ingestion and ordering.

use serde_json::json;

use super::*;
use crate::history_parse::{parse_history_rows, row_message_id};

const CONV: &str = "dm:inst:s1";

fn server_rows(rows: serde_json::Value) -> Vec<UnifiedMessage> {
    parse_history_rows(CONV, rows.as_array().unwrap())
}

fn ids(messages: &[UnifiedMessage]) -> Vec<&str> {
    messages.iter().map(|m| m.id.as_str()).collect()
}

fn live_reply(id: &str, seq: i64, text: &str) -> UnifiedMessage {
    UnifiedMessage {
        id: id.to_string(),
        conversation_id: CONV.to_string(),
        seq,
        role: "assistant".to_string(),
        sender_name: "yumeko".to_string(),
        text: text.to_string(),
        reasoning: Some("thought".to_string()),
        timestamp: 1_000,
        event_kind: "message.assistant".to_string(),
        ..UnifiedMessage::default()
    }
}

#[test]
fn optimistic_message_is_pending_with_stable_submission_identity() {
    let msg = build_optimistic_message(CONV, "hello", "sub-1", 4, 1_000, Vec::new());
    assert_eq!(msg.id, "client:sub-1");
    assert_eq!(msg.submission_id.as_deref(), Some("sub-1"));
    assert_eq!(msg.delivery_status.as_deref(), Some(STATUS_PENDING));
    assert_eq!(msg.seq, 4);
    assert!(msg.is_outgoing && msg.role == "user");
    assert!(is_provisional(&msg));
    assert_eq!(
        msg,
        build_optimistic_message(CONV, "hello", "sub-1", 4, 1_000, Vec::new())
    );
}

#[test]
fn upsert_dedupes_by_id_and_keeps_server_order() {
    let mut messages = Vec::new();
    for row in server_rows(json!([
        {"id": 10, "role": "assistant", "content": "ten"},
        {"id": 9, "role": "user", "content": "nine"},
        {"id": 10, "role": "assistant", "content": "ten (edited)"},
    ])) {
        upsert_message(&mut messages, row);
    }
    assert_eq!(ids(&messages), ["row:9", "row:10"]);
    assert_eq!(messages[1].text, "ten (edited)");
    assert_eq!(next_seq(&messages), 11);
}

#[test]
fn upsert_dedupes_by_submission_id_and_replaces_status() {
    let mut messages = vec![build_optimistic_message(
        CONV,
        "hello",
        "sub-1",
        1,
        1_000,
        Vec::new(),
    )];
    let confirmed = server_rows(json!([
        {"id": 31, "role": "user", "content": "hello", "submission_id": "sub-1", "timestamp": 1001}
    ]));
    upsert_message(&mut messages, confirmed[0].clone());
    assert_eq!(ids(&messages), ["row:31"]);
    assert_eq!(messages[0].delivery_status.as_deref(), Some("delivered"));
    assert_eq!(messages[0].submission_id.as_deref(), Some("sub-1"));

    // The same server row again changes nothing.
    upsert_message(&mut messages, confirmed[0].clone());
    assert_eq!(messages.len(), 1);
}

#[test]
fn upsert_collapses_a_server_row_and_its_optimistic_twin() {
    // The server row arrived first under its own id; the optimistic row is still around.
    let mut messages = server_rows(json!([{"id": 31, "role": "user", "content": "hello!"}]));
    messages.push(build_optimistic_message(
        CONV,
        "hello",
        "sub-1",
        32,
        1_000,
        Vec::new(),
    ));
    mark_submission_sent(
        &mut messages,
        "sub-1",
        Some("adm-1"),
        Some((row_message_id(31), 31)),
    );
    assert_eq!(ids(&messages), ["row:31"]);
    assert_eq!(messages[0].admission_id.as_deref(), Some("adm-1"));
}

#[test]
fn provisional_rows_sort_after_server_rows_until_reconciled() {
    let mut messages = server_rows(json!([
        {"id": 100, "role": "user", "content": "old"},
        {"id": 101, "role": "assistant", "content": "old reply"},
    ]));
    let seq = next_seq(&messages);
    upsert_message(
        &mut messages,
        build_optimistic_message(CONV, "new", "sub-1", seq, 1_000, Vec::new()),
    );
    // Row ids are global to the profile store, so they can jump past the provisional seq.
    merge_history(
        &mut messages,
        server_rows(json!([{"id": 250, "role": "user", "content": "from conduit"}])),
        false,
    );
    assert_eq!(
        ids(&messages),
        ["row:100", "row:101", "row:250", "client:sub-1"]
    );
}

#[test]
fn history_reload_reconciles_optimistic_send_by_text_without_duplicating() {
    let mut messages =
        server_rows(json!([{"id": 1, "role": "user", "content": "ok", "timestamp": 10}]));
    upsert_message(
        &mut messages,
        build_optimistic_message(CONV, "ok", "sub-1", 2, 5_000, Vec::new()),
    );
    mark_submission_sent(&mut messages, "sub-1", Some("adm-1"), None);
    assert_eq!(messages[1].delivery_status.as_deref(), Some(STATUS_SENT));

    let page = json!([
        {"id": 1, "role": "user", "content": "ok", "timestamp": 10},
        {"id": 7, "role": "user", "content": "ok", "timestamp": 5001},
        {"id": 8, "role": "assistant", "content": "done", "timestamp": 5002},
    ]);
    merge_history(&mut messages, server_rows(page.clone()), false);
    assert_eq!(ids(&messages), ["row:1", "row:7", "row:8"]);
    assert_eq!(messages[1].submission_id.as_deref(), Some("sub-1"));
    assert_eq!(messages[1].admission_id.as_deref(), Some("adm-1"));
    assert_eq!(messages[1].delivery_status.as_deref(), Some("delivered"));

    merge_history(&mut messages, server_rows(page), false);
    assert_eq!(messages.len(), 3);
}

#[test]
fn old_identical_text_does_not_swallow_a_new_pending_send() {
    let mut messages = vec![build_optimistic_message(
        CONV,
        "ok",
        "sub-1",
        1,
        900_000,
        Vec::new(),
    )];
    merge_history(
        &mut messages,
        server_rows(json!([{"id": 1, "role": "user", "content": "ok", "timestamp": 10}])),
        false,
    );
    assert_eq!(ids(&messages), ["row:1", "client:sub-1"]);
    assert_eq!(messages[1].delivery_status.as_deref(), Some(STATUS_PENDING));
}

#[test]
fn failed_send_stays_visible_until_the_server_confirms_it() {
    let mut messages = vec![build_optimistic_message(
        CONV,
        "retry me",
        "sub-1",
        1,
        1_000,
        Vec::new(),
    )];
    mark_submission_failed(&mut messages, "sub-1");
    assert_eq!(messages[0].delivery_status.as_deref(), Some(STATUS_FAILED));

    merge_history(
        &mut messages,
        server_rows(json!([{"id": 3, "role": "assistant", "content": "unrelated"}])),
        false,
    );
    assert_eq!(ids(&messages), ["row:3", "client:sub-1"]);
    assert_eq!(messages[1].delivery_status.as_deref(), Some(STATUS_FAILED));

    // A late acknowledgement must not be downgraded by an earlier failure mark.
    mark_submission_sent(&mut messages, "sub-1", None, None);
    mark_submission_failed(&mut messages, "sub-1");
    assert_eq!(messages[1].delivery_status.as_deref(), Some(STATUS_SENT));
}

#[test]
fn open_turn_rows_are_left_to_the_live_stream() {
    let mut messages = server_rows(json!([{"id": 1, "role": "user", "content": "first"}]));
    let page = json!([
        {"id": 1, "role": "user", "content": "first"},
        {"id": 2, "role": "assistant", "content": "first reply"},
        {"id": 3, "role": "user", "content": "from another client"},
        {"id": 4, "role": "assistant", "content": "partial, still streaming"},
        {"id": 5, "role": "tool", "content": "tool output"},
    ]);
    merge_history(&mut messages, server_rows(page.clone()), true);
    assert_eq!(ids(&messages), ["row:1", "row:2", "row:3"]);

    merge_history(&mut messages, server_rows(page), false);
    assert_eq!(
        ids(&messages),
        ["row:1", "row:2", "row:3", "row:4", "row:5"]
    );
}

#[test]
fn live_reply_is_replaced_by_its_server_row_with_matching_text() {
    let mut messages = server_rows(json!([{"id": 1, "role": "user", "content": "hi"}]));
    upsert_message(&mut messages, live_reply("dm-msg:s1:88", 2, "hello there"));
    merge_history(
        &mut messages,
        server_rows(json!([
            {"id": 1, "role": "user", "content": "hi"},
            {"id": 2, "role": "assistant", "content": "hello there", "timestamp": 1001},
        ])),
        false,
    );
    assert_eq!(ids(&messages), ["row:1", "row:2"]);
    assert_eq!(messages[1].reasoning.as_deref(), Some("thought"));
    assert_eq!(messages[1].sender_name, "yumeko");
}

#[test]
fn live_reply_is_superseded_by_its_turns_final_row_when_text_differs() {
    let mut messages = server_rows(json!([{"id": 1, "role": "user", "content": "hi"}]));
    upsert_message(
        &mut messages,
        live_reply("dm-msg:s1:88", 2, "part one\n\npart two"),
    );
    let page = json!([
        {"id": 1, "role": "user", "content": "hi"},
        {"id": 2, "role": "assistant", "content": "part one"},
        {"id": 3, "role": "tool", "content": "tool output"},
        {"id": 4, "role": "assistant", "content": "part two"},
    ]);
    merge_history(&mut messages, server_rows(page.clone()), false);
    assert_eq!(ids(&messages), ["row:1", "row:2", "row:3", "row:4"]);
    assert_eq!(messages[3].reasoning.as_deref(), Some("thought"));

    merge_history(&mut messages, server_rows(page), false);
    assert_eq!(messages.len(), 4);
}

#[test]
fn live_reply_survives_when_the_server_has_not_written_its_turn_yet() {
    let mut messages = server_rows(json!([{"id": 1, "role": "user", "content": "hi"}]));
    upsert_message(&mut messages, live_reply("dm-msg:s1:88", 2, "hello there"));
    merge_history(
        &mut messages,
        server_rows(json!([{"id": 1, "role": "user", "content": "hi"}])),
        false,
    );
    assert_eq!(ids(&messages), ["row:1", "dm-msg:s1:88"]);
}

#[test]
fn rows_without_server_identity_keep_server_order_and_merge_idempotently() {
    let page = json!([
        {"role": "user", "text": "b question", "timestamp": 10},
        {"role": "assistant", "text": "a answer", "timestamp": 10},
        {"role": "user", "text": "again", "timestamp": 10},
    ]);
    let mut messages = Vec::new();
    merge_history(&mut messages, server_rows(page.clone()), false);
    merge_history(&mut messages, server_rows(page), false);
    let texts: Vec<&str> = messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["b question", "a answer", "again"]);
}

#[test]
fn retag_moves_messages_and_rewrites_conversation_scoped_ids() {
    let mut messages = parse_history_rows(
        "dm:local:s1",
        &[
            json!({"sequence": 3, "text": "by seq"}),
            json!({"role": "user", "text": "no identity"}),
            json!({"id": 9, "role": "user", "content": "by row"}),
        ],
    );
    let hashed = messages[1].id.clone();
    retag_conversation(&mut messages, "dm:local:s1", CONV);
    assert!(messages.iter().all(|m| m.conversation_id == CONV));
    assert_eq!(messages[0].id, "hist:dm:inst:s1:3");
    assert_eq!(messages[1].id, hashed.replace("dm:local:s1", CONV));
    assert_eq!(messages[2].id, "row:9");
}
