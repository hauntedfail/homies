//! NDJSON JSON-RPC 2.0 frame types and parser for `hermes-gateway-v1`.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{HermesError, Result};
pub use crate::events::{
    notification_to_event, server_request_to_event, ClientCapabilities, GatewayEvent,
    GatewayReadyPayload, ProfileInfo, ServerPromptKind, ServerPromptRequest, ServerPromptResponse,
    SubagentInfo, TranscriptPage,
};

/// JSON-RPC protocol version string.
pub const JSONRPC_VERSION: &str = "2.0";

/// Official Hermes gateway WebSocket subprotocol identifier.
pub const GATEWAY_SUBPROTOCOL: &str = "hermes-gateway-v1";

/// Subprotocol prefix carrying the single-use HTTP socket ticket.
pub const GATEWAY_TICKET_SUBPROTOCOL_PREFIX: &str = "hermes-gateway-ticket.";

/// Maximum transcript page payload size enforced by the gateway protocol (2 MiB).
pub const MAX_TRANSCRIPT_PAGE_BYTES: usize = 2 * 1024 * 1024;

/// JSON-RPC 2.0 request/response identifier (string such as `srq-1` or integer).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RpcId {
    String(String),
    Number(i64),
}

impl RpcId {
    /// Canonical string representation used for correlation maps.
    pub fn to_key(&self) -> String {
        match self {
            Self::String(s) => s.clone(),
            Self::Number(n) => n.to_string(),
        }
    }
}

impl fmt::Display for RpcId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(s) => f.write_str(s),
            Self::Number(n) => write!(f, "{n}"),
        }
    }
}

impl From<String> for RpcId {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for RpcId {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<i64> for RpcId {
    fn from(value: i64) -> Self {
        Self::Number(value)
    }
}

impl From<u64> for RpcId {
    fn from(value: u64) -> Self {
        Self::Number(value as i64)
    }
}

/// JSON-RPC 2.0 request frame (used both client->server and server->client `srq-<n>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    pub id: RpcId,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl RpcRequest {
    /// Build a JSON-RPC 2.0 request frame.
    pub fn new(id: impl Into<RpcId>, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id: id.into(),
            method: method.into(),
            params,
        }
    }

    /// Serialize this request as a single NDJSON line terminated by `\n`.
    pub fn to_ndjson_line(&self) -> Result<String> {
        let mut raw = serde_json::to_string(self).map_err(|err| {
            HermesError::Protocol(format!("failed to serialize RPC request: {err}"))
        })?;
        raw.push('\n');
        Ok(raw)
    }
}

/// JSON-RPC 2.0 error object inside an `RpcResponse`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcErrorObject {
    pub code: i64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// JSON-RPC 2.0 response frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: RpcId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcErrorObject>,
}

impl RpcResponse {
    /// Build a successful JSON-RPC 2.0 response frame.
    pub fn ok(id: impl Into<RpcId>, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id: id.into(),
            result: Some(result),
            error: None,
        }
    }

    /// Build an error JSON-RPC 2.0 response frame.
    pub fn err(
        id: impl Into<RpcId>,
        code: i64,
        message: impl Into<String>,
        data: Option<Value>,
    ) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            id: id.into(),
            result: None,
            error: Some(RpcErrorObject {
                code,
                message: message.into(),
                data,
            }),
        }
    }

    /// Serialize this response as a single NDJSON line terminated by `\n`.
    pub fn to_ndjson_line(&self) -> Result<String> {
        let mut raw = serde_json::to_string(self).map_err(|err| {
            HermesError::Protocol(format!("failed to serialize RPC response: {err}"))
        })?;
        raw.push('\n');
        Ok(raw)
    }
}

/// JSON-RPC 2.0 notification frame (no `id` field).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RpcNotification {
    pub jsonrpc: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl RpcNotification {
    /// Build a JSON-RPC 2.0 notification frame.
    pub fn new(method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION.to_string(),
            method: method.into(),
            params,
        }
    }

    /// Serialize this notification as a single NDJSON line terminated by `\n`.
    pub fn to_ndjson_line(&self) -> Result<String> {
        let mut raw = serde_json::to_string(self).map_err(|err| {
            HermesError::Protocol(format!("failed to serialize RPC notification: {err}"))
        })?;
        raw.push('\n');
        Ok(raw)
    }
}

/// Parsed incoming JSON-RPC 2.0 frame discriminated by field shape.
#[derive(Debug, Clone, PartialEq)]
pub enum IncomingFrame {
    Response(RpcResponse),
    ServerRequest(RpcRequest),
    Notification(RpcNotification),
}

/// Parse a single NDJSON JSON-RPC 2.0 line into an `IncomingFrame`.
pub fn parse_ndjson_line(line: &str) -> Result<IncomingFrame> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(HermesError::Protocol("empty NDJSON line".to_string()));
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|err| HermesError::Protocol(format!("invalid JSON-RPC frame: {err}")))?;
    let obj = value
        .as_object()
        .ok_or_else(|| HermesError::Protocol("JSON-RPC frame must be a JSON object".to_string()))?;
    match obj.get("jsonrpc").and_then(Value::as_str) {
        Some(JSONRPC_VERSION) => {}
        Some(other) => {
            return Err(HermesError::Protocol(format!(
                "unsupported jsonrpc version '{other}'"
            )));
        }
        None => {
            return Err(HermesError::Protocol(
                "missing 'jsonrpc' field in frame".to_string(),
            ));
        }
    }

    let has_method = obj.get("method").and_then(Value::as_str).is_some();
    let has_id = obj.get("id").is_some_and(|v| !v.is_null());

    if has_method && has_id {
        let req: RpcRequest = serde_json::from_value(value).map_err(|err| {
            HermesError::Protocol(format!("malformed JSON-RPC server request: {err}"))
        })?;
        Ok(IncomingFrame::ServerRequest(req))
    } else if has_method {
        let notif: RpcNotification = serde_json::from_value(value).map_err(|err| {
            HermesError::Protocol(format!("malformed JSON-RPC notification: {err}"))
        })?;
        Ok(IncomingFrame::Notification(notif))
    } else if has_id && (obj.contains_key("result") || obj.contains_key("error")) {
        let resp: RpcResponse = serde_json::from_value(value)
            .map_err(|err| HermesError::Protocol(format!("malformed JSON-RPC response: {err}")))?;
        Ok(IncomingFrame::Response(resp))
    } else {
        Err(HermesError::Protocol(
            "JSON-RPC object is neither a request, response, nor notification".to_string(),
        ))
    }
}

/// Parse a WebSocket text frame containing either one JSON object or multiple NDJSON lines.
pub fn parse_ndjson_frames(payload: &str) -> Result<Vec<IncomingFrame>> {
    let trimmed = payload.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let lines: Vec<&str> = payload
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() == 1 {
        return Ok(vec![parse_ndjson_line(lines[0])?]);
    }
    let mut frames = Vec::with_capacity(lines.len());
    for line in &lines {
        match parse_ndjson_line(line) {
            Ok(frame) => frames.push(frame),
            Err(first_err) => {
                if let Ok(single) = parse_ndjson_line(trimmed) {
                    return Ok(vec![single]);
                }
                return Err(first_err);
            }
        }
    }
    Ok(frames)
}
