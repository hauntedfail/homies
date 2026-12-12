//! Direct-chat waiting rows from live WS `ServerRequest` frames and Conduit `/waiting` polling.
//!
//! Live `srq-<n>` requests delivered over `hermes-gateway-v1` take precedence so interactive
//! approvals, clarifications, sudo prompts, and secrets work even without `conduit_push`.

use homies_hermes::{
    AgentEndpoint, ServerPromptKind, ServerPromptRequest, WaitingItemRaw, WaitingResponse,
};
use serde_json::{Map, Value};

use crate::dto_views::{WaitingItemKind, WaitingItemView};

/// Metadata key recording how a direct waiting card arrived.
pub(crate) const WAITING_TRANSPORT_KEY: &str = "transport";
/// Transport tag for cards materialized from live WS `srq-<n>` requests.
pub(crate) const WAITING_TRANSPORT_WS: &str = "ws_server_request";
/// Transport tag for cards polled from Conduit HTTP `/waiting`.
pub(crate) const WAITING_TRANSPORT_HTTP: &str = "conduit_http";

/// Convert a live WS `ServerPromptRequest` (`srq-<n>`) into a [`WaitingItemView`].
pub fn server_request_to_waiting_item(
    ep: &AgentEndpoint,
    req: &ServerPromptRequest,
) -> WaitingItemView {
    server_request_to_waiting_item_for_gateway(&ep.id, &ep.display_name, req, None)
}

/// Convert a live WS `ServerPromptRequest` (`srq-<n>`) for `gateway_id` into a [`WaitingItemView`].
pub(crate) fn server_request_to_waiting_item_for_gateway(
    gateway_id: &str,
    gateway_label: &str,
    req: &ServerPromptRequest,
    execution_generation: Option<i64>,
) -> WaitingItemView {
    let kind = match &req.kind {
        ServerPromptKind::Approval => WaitingItemKind::Approval,
        ServerPromptKind::Clarify | ServerPromptKind::Other(_) => WaitingItemKind::Clarify,
        ServerPromptKind::Sudo => WaitingItemKind::Sudo,
        ServerPromptKind::Secret => WaitingItemKind::Secret,
    };
    let sid = req_session_id(req);
    let conv_id = sid.as_deref().map(|s| format!("dm:{gateway_id}:{s}"));
    let prompt_id = meta_str(req, &["prompt_id", "request_id", "question_id"])
        .unwrap_or_else(|| req.id.clone());
    let title = meta_str(req, &["title"]).unwrap_or_else(|| match kind {
        WaitingItemKind::Approval => "Approval needed".to_string(),
        WaitingItemKind::Clarify => "Clarification needed".to_string(),
        WaitingItemKind::Sudo => "Sudo password needed".to_string(),
        WaitingItemKind::Secret => "Secret input needed".to_string(),
        _ => "Input needed".to_string(),
    });
    let command = meta_str(req, &["command"]);
    let detail = if !req.prompt.trim().is_empty() {
        req.prompt.clone()
    } else {
        meta_str(req, &["summary", "description", "question"])
            .or_else(|| command.clone())
            .unwrap_or_default()
    };
    let options = if req.options.is_empty() && kind == WaitingItemKind::Approval {
        vec!["once".to_string(), "deny".to_string()]
    } else {
        req.options.clone()
    };

    let mut map = match &req.metadata {
        Value::Object(obj) => obj.clone(),
        _ => Map::new(),
    };
    map.insert(
        WAITING_TRANSPORT_KEY.to_string(),
        Value::String(WAITING_TRANSPORT_WS.to_string()),
    );
    map.insert(
        "server_request_id".to_string(),
        Value::String(req.id.clone()),
    );
    map.insert("prompt_id".to_string(), Value::String(prompt_id.clone()));
    map.entry("request_id".to_string())
        .or_insert_with(|| Value::String(prompt_id));
    if let Some(gen_val) = execution_generation {
        map.entry("execution_generation".to_string())
            .or_insert_with(|| Value::from(gen_val));
    }

    WaitingItemView {
        id: format!("ws:{gateway_id}:{}", req.id),
        kind,
        gateway_id: gateway_id.to_string(),
        gateway_label: gateway_label.to_string(),
        conversation_id: conv_id,
        room_id: None,
        session_id: sid,
        agent_label: gateway_label.to_string(),
        title,
        detail,
        command,
        options,
        metadata: Value::Object(map),
    }
}

/// Merge live WS `srq-<n>` waits and polled Conduit HTTP `/waiting` items without duplicates.
pub(crate) fn collect_ws_and_http_waiting(
    ep: &AgentEndpoint,
    live_requests: &[ServerPromptRequest],
    wr: Option<&WaitingResponse>,
    out: &mut Vec<WaitingItemView>,
) {
    let mut ws_items = Vec::with_capacity(live_requests.len());
    for req in live_requests {
        ws_items.push(server_request_to_waiting_item(ep, req));
    }
    let mut http_items = Vec::new();
    if let Some(response) = wr {
        collect_direct_waiting(ep, response, &mut http_items);
    }
    for item in http_items {
        let duplicate = ws_items.iter().any(|ws| same_waiting_prompt(ws, &item));
        if !duplicate {
            out.push(item);
        }
    }
    out.extend(ws_items);
}

/// True when `req` matches a `RequestCancelled { request_id }` notification.
pub(crate) fn server_request_matches_id(req: &ServerPromptRequest, request_id: &str) -> bool {
    if request_id.is_empty() {
        return false;
    }
    req.id == request_id
        || meta_str(req, &["prompt_id", "request_id"]).as_deref() == Some(request_id)
}

/// True when `item` on `gateway_id` matches a cancelled `request_id` or `srq-<n>` id.
pub(crate) fn matches_cancelled_request(
    item: &WaitingItemView,
    gateway_id: &str,
    request_id: &str,
) -> bool {
    if item.gateway_id != gateway_id || request_id.is_empty() {
        return false;
    }
    if item.id == request_id
        || item.id == format!("ws:{gateway_id}:{request_id}")
        || item.id == format!("direct:{gateway_id}:{request_id}")
    {
        return true;
    }
    ["server_request_id", "request_id", "prompt_id"]
        .iter()
        .any(|key| item.metadata.get(*key).and_then(Value::as_str) == Some(request_id))
}

/// Collect direct-chat waiting items from a polled Conduit `/waiting` HTTP response.
pub(crate) fn collect_direct_waiting(
    ep: &AgentEndpoint,
    wr: &WaitingResponse,
    out: &mut Vec<WaitingItemView>,
) {
    for row in &wr.waiting {
        match row.kind.as_deref() {
            Some("approval") => {
                push_waiting_row(ep, WaitingItemKind::Approval, "Approval needed", row, out)
            }
            Some("question") | Some("clarify") => {
                push_waiting_row(ep, WaitingItemKind::Clarify, "Question", row, out)
            }
            _ => {}
        }
    }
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
        .unwrap_or_else(|| sid.clone().unwrap_or_else(|| "req".to_string()));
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
    let mut options = first_question
        .and_then(|q| q.get("choices").or_else(|| q.get("options")))
        .and_then(Value::as_array)
        .map(|list| extract_option_labels(list))
        .unwrap_or_default();
    if options.is_empty() {
        options = extract_option_labels(&row.options);
    }
    if options.is_empty() && kind == WaitingItemKind::Approval {
        options = vec!["once".to_string(), "deny".to_string()];
    }

    let mut metadata = serde_json::to_value(row).unwrap_or_default();
    if let Value::Object(map) = &mut metadata {
        map.insert(
            WAITING_TRANSPORT_KEY.to_string(),
            Value::String(WAITING_TRANSPORT_HTTP.to_string()),
        );
        map.insert("question_id".to_string(), Value::String(question_id));
        map.insert("request_id".to_string(), Value::String(req_id.clone()));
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
    let options = extract_option_labels(&raw.options);
    let mut metadata = serde_json::to_value(raw).unwrap_or_default();
    if let Value::Object(map) = &mut metadata {
        map.insert(
            WAITING_TRANSPORT_KEY.to_string(),
            Value::String(WAITING_TRANSPORT_HTTP.to_string()),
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
        metadata,
    });
}

fn same_waiting_prompt(ws: &WaitingItemView, http: &WaitingItemView) -> bool {
    if ws.gateway_id != http.gateway_id || ws.kind != http.kind {
        return false;
    }
    let ws_pid = ws.metadata.get("prompt_id").and_then(Value::as_str);
    let http_rid = http.metadata.get("request_id").and_then(Value::as_str);
    if ws_pid.is_some() && ws_pid == http_rid {
        return true;
    }
    ws.session_id.is_some() && ws.session_id == http.session_id
}

fn req_session_id(req: &ServerPromptRequest) -> Option<String> {
    meta_str(req, &["session_id"]).or_else(|| {
        req.metadata
            .get("session_ids")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

fn meta_str(req: &ServerPromptRequest, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        req.metadata
            .get(*key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    })
}

fn extract_option_labels(list: &[Value]) -> Vec<String> {
    list.iter()
        .filter_map(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.get("label").and_then(Value::as_str).map(str::to_string))
        })
        .collect()
}

#[cfg(test)]
#[path = "direct_waiting_test.rs"]
mod tests;
