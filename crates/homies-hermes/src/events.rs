//! Typed gateway events, handshake payloads, interactive prompts, and fleet DTOs.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{HermesError, Result};
use crate::protocol::{RpcId, RpcNotification, RpcRequest, RpcResponse};

/// Payload delivered in the initial `gateway.ready` notification.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GatewayReadyPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heartbeat_timeout_secs: Option<u64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Client capability advertisement sent immediately after `gateway.ready`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientCapabilities {
    pub server_requests: bool,
}

/// Classification for interactive `srq-<n>` server requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerPromptKind {
    Approval,
    Clarify,
    Sudo,
    Secret,
    Other(String),
}

impl ServerPromptKind {
    /// Map a method name or `kind` string onto a typed prompt variant.
    pub fn from_name(raw: &str) -> Self {
        let normalized = raw.trim().to_ascii_lowercase();
        let leaf = normalized.rsplit('.').next().unwrap_or(&normalized);
        match leaf {
            "approval" | "approve" => Self::Approval,
            "clarify" | "clarification" => Self::Clarify,
            "sudo" => Self::Sudo,
            "secret" => Self::Secret,
            _ => Self::Other(raw.to_string()),
        }
    }
}

/// Interactive server-to-client request (`srq-<n>`) awaiting user input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerPromptRequest {
    pub id: String,
    pub kind: ServerPromptKind,
    pub prompt: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub metadata: Value,
}

/// Client reply to an interactive `srq-<n>` server request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerPromptResponse {
    pub id: String,
    pub result: Value,
}

impl ServerPromptResponse {
    /// Create a response matching the given server request ID.
    pub fn new(id: impl Into<String>, result: Value) -> Self {
        Self {
            id: id.into(),
            result,
        }
    }

    /// Convert into a JSON-RPC 2.0 response frame carrying the matching `srq-<n>` ID.
    pub fn to_rpc_response(&self) -> RpcResponse {
        RpcResponse::ok(RpcId::String(self.id.clone()), self.result.clone())
    }

    /// Serialize as a single NDJSON JSON-RPC 2.0 response line.
    pub fn to_ndjson_line(&self) -> Result<String> {
        self.to_rpc_response().to_ndjson_line()
    }
}

/// Typed streaming and lifecycle events emitted by a `GatewayConnection`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GatewayEvent {
    Ready(GatewayReadyPayload),
    MessageDelta {
        run_id: Option<String>,
        session_id: Option<String>,
        text: String,
    },
    ThinkingDelta {
        run_id: Option<String>,
        session_id: Option<String>,
        text: String,
    },
    ToolCall {
        run_id: Option<String>,
        call_id: String,
        name: String,
        arguments: Value,
    },
    ToolResult {
        run_id: Option<String>,
        call_id: String,
        name: String,
        output: Value,
        is_error: bool,
    },
    RunStatus {
        run_id: String,
        status: String,
        detail: Option<String>,
    },
    ServerRequest(ServerPromptRequest),
    RequestCancelled {
        request_id: String,
        reason: Option<String>,
    },
    RawNotification {
        method: String,
        params: Value,
    },
}

/// Profile metadata returned by `profiles.list`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Cursor-paginated transcript slice returned by `session.transcript`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TranscriptPage {
    #[serde(default, alias = "messages")]
    pub items: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(default)]
    pub has_more: bool,
}

/// Subagent status record returned by `subagent.list`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SubagentInfo {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Convert a JSON-RPC notification into a typed `GatewayEvent`.
pub fn notification_to_event(notif: RpcNotification) -> Result<GatewayEvent> {
    let params = notif.params.unwrap_or(Value::Null);
    match notif.method.as_str() {
        "gateway.ready" => {
            let ready: GatewayReadyPayload = if params.is_null() {
                GatewayReadyPayload::default()
            } else {
                serde_json::from_value(params).map_err(|err| {
                    HermesError::Protocol(format!("invalid gateway.ready payload: {err}"))
                })?
            };
            Ok(GatewayEvent::Ready(ready))
        }
        "message.delta" => Ok(GatewayEvent::MessageDelta {
            run_id: str_field(&params, &["run_id"]),
            session_id: str_field(&params, &["session_id"]),
            text: str_field(&params, &["text", "delta"]).unwrap_or_default(),
        }),
        "thinking.delta" => Ok(GatewayEvent::ThinkingDelta {
            run_id: str_field(&params, &["run_id"]),
            session_id: str_field(&params, &["session_id"]),
            text: str_field(&params, &["text", "delta"]).unwrap_or_default(),
        }),
        "tool.call" => Ok(GatewayEvent::ToolCall {
            run_id: str_field(&params, &["run_id"]),
            call_id: str_field(&params, &["call_id", "id"]).unwrap_or_default(),
            name: str_field(&params, &["name", "tool"]).unwrap_or_default(),
            arguments: params
                .get("arguments")
                .or_else(|| params.get("args"))
                .cloned()
                .unwrap_or_else(|| Value::Object(Map::new())),
        }),
        "tool.result" => Ok(GatewayEvent::ToolResult {
            run_id: str_field(&params, &["run_id"]),
            call_id: str_field(&params, &["call_id", "id"]).unwrap_or_default(),
            name: str_field(&params, &["name", "tool"]).unwrap_or_default(),
            output: params
                .get("output")
                .or_else(|| params.get("result"))
                .cloned()
                .unwrap_or(Value::Null),
            is_error: params
                .get("is_error")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }),
        "run.status" | "run.started" | "run.completed" | "run.failed" | "run.cancelled" => {
            let fallback_status = notif
                .method
                .strip_prefix("run.")
                .unwrap_or("unknown")
                .to_string();
            Ok(GatewayEvent::RunStatus {
                run_id: str_field(&params, &["run_id", "id"]).unwrap_or_default(),
                status: str_field(&params, &["status"]).unwrap_or(fallback_status),
                detail: str_field(&params, &["detail", "error", "message"]),
            })
        }
        "request.cancel" => Ok(GatewayEvent::RequestCancelled {
            request_id: str_field(&params, &["request_id", "id"]).unwrap_or_default(),
            reason: str_field(&params, &["reason", "message"]),
        }),
        _ => Ok(GatewayEvent::RawNotification {
            method: notif.method,
            params,
        }),
    }
}

/// Convert an incoming `srq-<n>` JSON-RPC request into a `GatewayEvent::ServerRequest`.
pub fn server_request_to_event(req: RpcRequest) -> GatewayEvent {
    let params = req.params.unwrap_or_else(|| Value::Object(Map::new()));
    let kind_source = str_field(&params, &["kind", "type"]).unwrap_or(req.method);
    let prompt = str_field(&params, &["prompt", "message", "question"]).unwrap_or_default();
    let options = extract_options(&params);
    GatewayEvent::ServerRequest(ServerPromptRequest {
        id: req.id.to_key(),
        kind: ServerPromptKind::from_name(&kind_source),
        prompt,
        options,
        metadata: params,
    })
}

fn str_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str).map(str::to_string))
}

fn extract_options(value: &Value) -> Vec<String> {
    let Some(items) = value.get("options").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            item.as_str()
                .map(str::to_string)
                .or_else(|| str_field(item, &["label", "value", "id"]))
        })
        .collect()
}
