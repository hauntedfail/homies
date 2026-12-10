//! Direct-chat waiting rows from a gateway's `/waiting` response.
//!
//! Conduit lists one row per chat that waits on the user, newest first; each
//! row names the chat's ids, a summary, and (for a question) its answer card.
//! Older gateways split the same waits into `approvals`/`clarify`/`questions`.

use homies_hermes::{AgentEndpoint, WaitingItemRaw, WaitingResponse};
use serde_json::Value;

use crate::dto_views::{WaitingItemKind, WaitingItemView};

pub(crate) fn collect_direct_waiting(
    ep: &AgentEndpoint,
    wr: &WaitingResponse,
    out: &mut Vec<WaitingItemView>,
) {
    // Current Conduit shape: one row per waiting chat, newest first. Each row
    // carries the chat's ids, a summary, and (for a question) its card.
    for row in &wr.waiting {
        match row.kind.as_deref() {
            Some("approval") => {
                push_waiting_row(ep, WaitingItemKind::Approval, "Approval needed", row, out)
            }
            Some("question") | Some("clarify") => {
                push_waiting_row(ep, WaitingItemKind::Clarify, "Question", row, out)
            }
            // A workstream row names a bot's job, not a chat answer.
            _ => {}
        }
    }
    // Older gateways send the batches split by kind.
    for appr in &wr.approvals {
        push_waiting_raw(ep, WaitingItemKind::Approval, "Approval needed", appr, out);
    }
    for clar in &wr.clarify {
        push_waiting_raw(
            ep,
            WaitingItemKind::Clarify,
            "Clarification needed",
            clar,
            out,
        );
    }
    for q in &wr.questions {
        push_waiting_raw(ep, WaitingItemKind::Clarify, "Question", q, out);
    }
}

/// A "Needs you" row, whose question card (when it has one) rides in `decision`.
fn push_waiting_row(
    ep: &AgentEndpoint,
    kind: WaitingItemKind,
    fallback_title: &str,
    row: &WaitingItemRaw,
    out: &mut Vec<WaitingItemView>,
) {
    let sid = row
        .session_id
        .clone()
        .or_else(|| row.session_ids.first().cloned());
    let conv_id = sid.as_deref().map(|s| format!("dm:{}:{s}", ep.id));
    let decision = row.decision.as_ref().and_then(Value::as_object);
    let first_question = decision
        .and_then(|d| d.get("questions"))
        .and_then(Value::as_array)
        .and_then(|list| list.first())
        .and_then(Value::as_object);
    let req_id = row
        .request_id
        .clone()
        .or_else(|| {
            decision
                .and_then(|d| d.get("request_id"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .or_else(|| row.id.clone())
        .unwrap_or_else(|| "req".to_string());
    let question_id = row
        .question_id
        .clone()
        .or_else(|| {
            first_question
                .and_then(|q| q.get("question_id").or_else(|| q.get("qid")))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| "q1".to_string());
    let detail = first_question
        .and_then(|q| q.get("question"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| row.summary.clone())
        .or_else(|| row.prompt.clone())
        .or_else(|| row.question.clone())
        .or_else(|| row.command.clone())
        .unwrap_or_default();
    let mut options: Vec<String> = first_question
        .and_then(|q| q.get("choices").or_else(|| q.get("options")))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
                })
                .collect()
        })
        .unwrap_or_default();
    if options.is_empty() {
        options = row
            .options
            .iter()
            .filter_map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .or_else(|| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
            })
            .collect();
    }
    if options.is_empty() && kind == WaitingItemKind::Approval {
        options = vec!["once".to_string(), "deny".to_string()];
    }

    let mut metadata = serde_json::to_value(row).unwrap_or_default();
    if let Value::Object(map) = &mut metadata {
        map.insert(
            "question_id".to_string(),
            Value::String(question_id.clone()),
        );
    }

    out.push(WaitingItemView {
        id: format!("direct:{}:{req_id}", ep.id),
        kind,
        gateway_id: ep.id.clone(),
        gateway_label: ep.display_name.clone(),
        conversation_id: conv_id,
        room_id: None,
        session_id: sid,
        agent_label: ep.display_name.clone(),
        title: row
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| fallback_title.to_string()),
        detail,
        command: row.command.clone(),
        options,
        metadata,
    });
}

fn push_waiting_raw(
    ep: &AgentEndpoint,
    kind: WaitingItemKind,
    fallback_title: &str,
    raw: &WaitingItemRaw,
    out: &mut Vec<WaitingItemView>,
) {
    let sid = raw
        .session_id
        .clone()
        .or_else(|| raw.session_ids.first().cloned());
    let conv_id = sid.as_deref().map(|s| format!("dm:{}:{s}", ep.id));
    let req_id = raw
        .request_id
        .clone()
        .or_else(|| raw.id.clone())
        .unwrap_or_else(|| "req".to_string());
    let detail = raw
        .prompt
        .clone()
        .or_else(|| raw.summary.clone())
        .or_else(|| raw.question.clone())
        .or_else(|| raw.command.clone())
        .unwrap_or_default();
    let options = raw
        .options
        .iter()
        .filter_map(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
        })
        .collect::<Vec<_>>();

    out.push(WaitingItemView {
        id: format!("direct:{}:{req_id}", ep.id),
        kind,
        gateway_id: ep.id.clone(),
        gateway_label: ep.display_name.clone(),
        conversation_id: conv_id,
        room_id: None,
        session_id: sid,
        agent_label: ep.display_name.clone(),
        title: raw
            .title
            .clone()
            .unwrap_or_else(|| fallback_title.to_string()),
        detail,
        command: raw.command.clone(),
        options: if options.is_empty() && kind == WaitingItemKind::Approval {
            vec!["once".to_string(), "deny".to_string()]
        } else {
            options
        },
        metadata: serde_json::to_value(raw).unwrap_or_default(),
    });
}
