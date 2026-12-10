//! Transcript row parsing that preserves the server's identity, ordering key, and timestamp.
//!
//! Hermes rows carry a durable integer row id (`row_id` on `session.resume`, `id` on the REST
//! transcript page) that also orders the transcript, so it becomes both the message id and `seq`.

use std::collections::HashMap;

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::dto_views::{AttachmentView, UnifiedMessage};

/// Id prefix of a row the server identified by its durable transcript row id.
pub(crate) const ROW_ID_PREFIX: &str = "row:";
/// Id prefix of a row the server gave no identity at all; derived from its content.
pub(crate) const CONTENT_ID_PREFIX: &str = "histh:";

/// Server-assigned message ids, strongest first.
const SERVER_ID_KEYS: [&str; 3] = ["id", "message_id", "uuid"];
/// Client idempotency keys, usable as an id only when the server assigned none.
const CLIENT_ID_KEYS: [&str; 2] = ["client_id", "submission_id"];
const SEQ_KEYS: [&str; 3] = ["seq", "sequence", "message_seq"];
const TIMESTAMP_KEYS: [&str; 3] = ["timestamp", "created_at", "time"];

/// Message id for a durable transcript row id.
pub(crate) fn row_message_id(row_id: i64) -> String {
    format!("{ROW_ID_PREFIX}{row_id}")
}

/// Parse a batch of server rows in server order, skipping hidden and empty rows.
pub(crate) fn parse_history_rows(conv_id: &str, rows: &[Value]) -> Vec<UnifiedMessage> {
    let mut seen: HashMap<String, u32> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(mut msg) = parse_history_row(conv_id, row) else {
            continue;
        };
        if msg.id.starts_with(CONTENT_ID_PREFIX) {
            // Identical unidentified rows in one batch stay distinct, in server order.
            let count = seen.entry(msg.id.clone()).or_insert(0);
            if *count > 0 {
                msg.id = format!("{}:{}", msg.id, *count);
            }
            *count += 1;
        }
        out.push(msg);
    }
    out
}

/// Parse one server row. `seq` is the server's ordering key, or `0` when it sent none.
pub(crate) fn parse_history_row(conv_id: &str, row: &Value) -> Option<UnifiedMessage> {
    if row.get("display_kind").and_then(Value::as_str) == Some("hidden") {
        return None;
    }
    let role = row
        .get("role")
        .and_then(Value::as_str)
        .unwrap_or("assistant")
        .to_string();
    let text = row_text(row);
    let attachments = parse_attachments(row.get("attachments"));
    if text.is_empty() && attachments.is_empty() {
        return None;
    }

    let row_id = int_field(row, &["row_id"]).or_else(|| row.get("id").and_then(Value::as_i64));
    let explicit_seq = int_field(row, &SEQ_KEYS);
    let timestamp = TIMESTAMP_KEYS
        .iter()
        .find_map(|key| row.get(*key).and_then(epoch_seconds))
        .unwrap_or(0);
    let id = SERVER_ID_KEYS
        .iter()
        .find_map(|key| str_field(row, key))
        .or_else(|| row_id.map(row_message_id))
        .or_else(|| CLIENT_ID_KEYS.iter().find_map(|key| str_field(row, key)))
        .or_else(|| explicit_seq.map(|seq| format!("hist:{conv_id}:{seq}")))
        .unwrap_or_else(|| content_id(conv_id, &role, timestamp, &text));

    let is_outgoing = role == "user";
    Some(UnifiedMessage {
        id,
        conversation_id: conv_id.to_string(),
        seq: explicit_seq.or(row_id).unwrap_or(0),
        sender_name: if is_outgoing { "You" } else { "Hermes" }.to_string(),
        is_outgoing,
        text,
        reasoning: str_field(row, "reasoning"),
        timestamp,
        delivery_status: Some("delivered".to_string()),
        event_kind: format!("message.{role}"),
        submission_id: str_field(row, "submission_id").or_else(|| str_field(row, "input_id")),
        client_id: str_field(row, "client_id"),
        attachments,
        role,
        ..UnifiedMessage::default()
    })
}

/// Display text of a row: `text`, a string `content`, or the text parts of structured content.
fn row_text(row: &Value) -> String {
    if let Some(text) = row.get("text").and_then(Value::as_str) {
        return text.to_string();
    }
    match row.get("content") {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|part| {
                part.as_str()
                    .or_else(|| part.get("text").and_then(Value::as_str))
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn parse_attachments(value: Option<&Value>) -> Vec<AttachmentView> {
    let Some(items) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let path = item
                .as_str()
                .map(str::to_string)
                .or_else(|| str_field(item, "path"))?;
            let name = ["name", "filename"]
                .iter()
                .find_map(|key| str_field(item, key));
            let mime = ["mime", "mime_type", "content_type"]
                .iter()
                .find_map(|key| str_field(item, key))
                .unwrap_or_else(|| mime_from_path(&path).to_string());
            let size = ["size", "bytes"]
                .iter()
                .find_map(|key| item.get(*key).and_then(Value::as_u64));
            let url = ["url", "data_url"]
                .iter()
                .find_map(|key| str_field(item, key));
            Some(AttachmentView {
                path,
                mime,
                name,
                size,
                url,
            })
        })
        .collect()
}

/// Best-effort MIME type from a file extension.
pub(crate) fn mime_from_path(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or_default();
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "txt" | "md" => "text/plain",
        _ => "application/octet-stream",
    }
}

fn str_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn int_field(value: &Value, keys: &[&str]) -> Option<i64> {
    keys.iter().find_map(|key| {
        let raw = value.get(*key)?;
        raw.as_i64()
            .or_else(|| raw.as_f64().map(|f| f as i64))
            .or_else(|| raw.as_str().and_then(|s| s.trim().parse().ok()))
    })
}

/// Normalize integer, float, or numeric-string epoch values (seconds or milliseconds) to seconds.
fn epoch_seconds(value: &Value) -> Option<i64> {
    let raw = value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()))?;
    if !raw.is_finite() || raw <= 0.0 {
        return None;
    }
    let secs = if raw >= 1.0e11 { raw / 1000.0 } else { raw };
    Some(secs as i64)
}

fn content_id(conv_id: &str, role: &str, timestamp: i64, text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(role.as_bytes());
    hasher.update([0x1f]);
    hasher.update(timestamp.to_be_bytes());
    hasher.update([0x1f]);
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    format!("{CONTENT_ID_PREFIX}{conv_id}:{}", hex::encode(&digest[..8]))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn resume_row_keeps_row_id_as_identity_and_order() {
        let row = json!({"role": "user", "text": "hi", "row_id": 412, "timestamp": 1765300000.75});
        let msg = parse_history_row("dm:inst:s1", &row).unwrap();
        assert_eq!(msg.id, "row:412");
        assert_eq!(msg.seq, 412);
        assert_eq!(msg.timestamp, 1_765_300_000);
        assert!(msg.is_outgoing);
        assert_eq!(msg.delivery_status.as_deref(), Some("delivered"));
    }

    #[test]
    fn rest_row_with_numeric_id_matches_resume_identity() {
        let rest = json!({"id": 412, "role": "user", "content": "hi", "timestamp": 1765300000});
        let msg = parse_history_row("dm:inst:s1", &rest).unwrap();
        assert_eq!(msg.id, "row:412");
        assert_eq!(msg.seq, 412);
    }

    #[test]
    fn explicit_server_id_seq_and_idempotency_keys_are_preserved() {
        let row = json!({
            "id": "msg-9", "seq": 7, "role": "assistant", "content": "ok",
            "created_at": 1765300000123i64, "submission_id": "sub-1", "client_id": "cli-1",
            "reasoning": "because"
        });
        let msg = parse_history_row("c", &row).unwrap();
        assert_eq!(msg.id, "msg-9");
        assert_eq!(msg.seq, 7);
        assert_eq!(msg.timestamp, 1_765_300_000);
        assert_eq!(msg.submission_id.as_deref(), Some("sub-1"));
        assert_eq!(msg.client_id.as_deref(), Some("cli-1"));
        assert_eq!(msg.reasoning.as_deref(), Some("because"));
        assert!(!msg.is_outgoing);

        // A durable row id outranks client idempotency keys, which stay on the message.
        let both = json!({"id": 31, "role": "user", "content": "x", "submission_id": "sub-1"});
        let both = parse_history_row("c", &both).unwrap();
        assert_eq!(both.id, "row:31");
        assert_eq!(both.submission_id.as_deref(), Some("sub-1"));
        let client_only = json!({"role": "user", "text": "x", "client_id": "cli-2"});
        assert_eq!(parse_history_row("c", &client_only).unwrap().id, "cli-2");

        let by_seq = parse_history_row("c", &json!({"sequence": 3, "text": "x"})).unwrap();
        assert_eq!(by_seq.id, "hist:c:3");
        assert_eq!(by_seq.seq, 3);
    }

    #[test]
    fn unidentified_rows_get_stable_distinct_ids_and_no_invented_seq() {
        let rows = vec![
            json!({"role": "user", "text": "ok", "timestamp": 10}),
            json!({"role": "user", "text": "ok", "timestamp": 10}),
            json!({"role": "assistant", "text": "sure"}),
        ];
        let first = parse_history_rows("c", &rows);
        let second = parse_history_rows("c", &rows);
        assert_eq!(first, second);
        assert_eq!(first.len(), 3);
        assert!(first.iter().all(|m| m.seq == 0));
        assert!(first.iter().all(|m| m.id.starts_with(CONTENT_ID_PREFIX)));
        assert_ne!(first[0].id, first[1].id);
        assert_eq!(first[2].timestamp, 0);
    }

    #[test]
    fn hidden_and_empty_rows_are_skipped_and_structured_content_is_flattened() {
        let hidden = json!({"role": "user", "text": "x", "display_kind": "hidden"});
        assert!(parse_history_row("c", &hidden).is_none());
        assert!(parse_history_row("c", &json!({"role": "assistant", "content": null})).is_none());
        let parts = json!({"id": 5, "role": "user", "content": [
            {"type": "text", "text": "look"},
            {"type": "image_url", "image_url": {"url": "data:image/png;base64,AAAA"}},
            {"type": "text", "text": "here"}
        ]});
        assert_eq!(parse_history_row("c", &parts).unwrap().text, "look\nhere");
    }

    #[test]
    fn attachments_are_parsed_from_objects_and_bare_paths() {
        let row = json!({"row_id": 1, "role": "user", "text": "", "attachments": [
            {"path": "/cache/a.PNG", "name": "a.PNG", "size": 2048},
            {"path": "/cache/b.bin", "mime_type": "application/zip"},
            "/cache/c.jpeg",
            {"name": "no-path"}
        ]});
        let msg = parse_history_row("c", &row).unwrap();
        assert_eq!(msg.attachments.len(), 3);
        assert_eq!(msg.attachments[0].mime, "image/png");
        assert_eq!(msg.attachments[0].name.as_deref(), Some("a.PNG"));
        assert_eq!(msg.attachments[0].size, Some(2048));
        assert_eq!(msg.attachments[1].mime, "application/zip");
        assert_eq!(msg.attachments[2].path, "/cache/c.jpeg");
        assert_eq!(msg.attachments[2].mime, "image/jpeg");
    }
}
