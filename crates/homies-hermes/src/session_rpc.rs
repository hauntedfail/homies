//! Canonical 1:1 session, prompt, approval, clarify, and subagent RPC methods.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::client::GatewayConnection;
use crate::error::{HermesError, Result};
use crate::protocol::{
    ProfileInfo, ServerPromptResponse, SubagentInfo, TranscriptPage, MAX_TRANSCRIPT_PAGE_BYTES,
};

/// Session list row returned by canonical `session.list`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionListRow {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub started_at: Option<f64>,
    #[serde(default)]
    pub message_count: u64,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub resolved_id: Option<String>,
    #[serde(default)]
    pub root_title: Option<String>,
}

impl SessionListRow {
    /// Returns the non-empty stored or runtime identifier returned by either canonical or legacy gateways.
    pub fn effective_id(&self) -> &str {
        if !self.session_id.is_empty() {
            &self.session_id
        } else {
            &self.id
        }
    }
}

/// Model capability flags exposed by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapability {
    #[serde(default)]
    pub reasoning: bool,
    #[serde(default)]
    pub fast: bool,
}

/// Provider catalog row returned by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayModelProvider {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_current: bool,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub capabilities: HashMap<String, ModelCapability>,
}

/// Live model & provider catalog returned by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayModelOptions {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub providers: Vec<GatewayModelProvider>,
}

impl GatewayConnection {
    pub fn is_session_authority(&self) -> bool {
        self.ready_payload().session_authority
    }

    pub async fn gateway_ping(&self) -> Result<bool> {
        let val = self.call_rpc("gateway.ping", None).await?;
        Ok(val.get("ok").and_then(Value::as_bool).unwrap_or(true))
    }

    pub async fn profiles_list(&self) -> Result<Vec<ProfileInfo>> {
        let value = self.call_rpc("profiles.list", None).await?;
        let list_val = value.get("profiles").cloned().unwrap_or(value);
        serde_json::from_value(list_val)
            .map_err(|err| HermesError::Protocol(format!("invalid profiles.list result: {err}")))
    }

    pub async fn model_options(
        &self,
        profile: Option<&str>,
        refresh: bool,
    ) -> Result<GatewayModelOptions> {
        let mut params = json!({
            "explicit_only": false,
            "include_unconfigured": false,
            "refresh": refresh,
        });
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        let value = self.call_rpc("model.options", Some(params)).await?;
        let model = value
            .get("model")
            .and_then(Value::as_str)
            .map(str::to_string);
        let provider = value
            .get("provider")
            .and_then(Value::as_str)
            .map(str::to_string);
        let providers = value
            .get("providers")
            .cloned()
            .map(serde_json::from_value::<Vec<GatewayModelProvider>>)
            .transpose()
            .map_err(|err| {
                HermesError::Protocol(format!("invalid model.options providers: {err}"))
            })?
            .unwrap_or_default();
        Ok(GatewayModelOptions {
            model,
            provider,
            providers,
        })
    }

    pub async fn config_set(
        &self,
        session_id: Option<&str>,
        key: &str,
        value: &str,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({ "key": key, "value": value });
        if let Some(sid) = session_id.map(str::trim).filter(|s| !s.is_empty()) {
            params["session_id"] = Value::String(sid.to_string());
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        self.call_rpc("config.set", Some(params)).await
    }

    pub async fn sessions_list(
        &self,
        scope: &str,
        limit: u32,
        include_hidden: bool,
        profile: Option<&str>,
    ) -> Result<Vec<SessionListRow>> {
        let mut params = json!({
            "limit": limit,
            "include_hidden": include_hidden,
        });
        if self.is_session_authority() && !scope.trim().is_empty() {
            params["scope"] = Value::String(scope.trim().to_string());
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        let value = self.call_rpc("session.list", Some(params)).await?;
        let list_val = value.get("sessions").cloned().unwrap_or(value);
        serde_json::from_value(list_val)
            .map_err(|err| HermesError::Protocol(format!("invalid session.list result: {err}")))
    }

    pub async fn session_create(
        &self,
        title: Option<&str>,
        profile: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({ "source": "gui" });
        if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
            params["title"] = Value::String(t.to_string());
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        if let Some(m) = model.map(str::trim).filter(|s| !s.is_empty()) {
            params["model"] = Value::String(m.to_string());
        }
        if let Some(r) = reasoning_effort.map(str::trim).filter(|s| !s.is_empty()) {
            params["reasoning"] = Value::String(r.to_string());
        }
        self.call_rpc("session.create", Some(params)).await
    }

    pub async fn session_resume(&self, session_id: &str, profile: Option<&str>) -> Result<Value> {
        let mut params = json!({ "session_id": session_id });
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        self.call_rpc("session.resume", Some(params)).await
    }

    pub async fn session_events_since(
        &self,
        session_id: &str,
        last_sequence: i64,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({
            "session_id": session_id,
        });
        if self.is_session_authority() {
            params["last_sequence"] = Value::from(last_sequence);
        } else {
            params["last_seen"] = Value::from(last_sequence);
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        self.call_rpc("session.events.since", Some(params)).await
    }

    pub async fn session_interrupt(
        &self,
        session_id: &str,
        execution_generation: i64,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({ "session_id": session_id });
        if self.is_session_authority() {
            params["execution_generation"] = Value::from(execution_generation);
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        self.call_rpc("session.interrupt", Some(params)).await
    }

    pub async fn prompt_submit(
        &self,
        session_id: &str,
        text: &str,
        submission_id: Option<&str>,
        profile: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({
            "session_id": session_id,
            "text": text,
        });
        if self.is_session_authority() {
            params["surface"] = Value::String("desktop".to_string());
            if let Some(sid) = submission_id {
                params["submission_id"] = Value::String(sid.to_string());
            }
        }
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            params["profile"] = Value::String(p.to_string());
        }
        if let Some(m) = model.map(str::trim).filter(|s| !s.is_empty()) {
            params["model"] = Value::String(m.to_string());
        }
        if let Some(r) = reasoning_effort.map(str::trim).filter(|s| !s.is_empty()) {
            params["reasoning_effort"] = Value::String(r.to_string());
            params["reasoning"] = Value::String(r.to_string());
        }
        self.call_rpc("prompt.submit", Some(params)).await
    }

    pub async fn approval_respond(
        &self,
        session_id: &str,
        execution_generation: i64,
        prompt_id: &str,
        choice: &str,
    ) -> Result<Value> {
        let params = if self.is_session_authority() {
            json!({
                "session_id": session_id,
                "execution_generation": execution_generation,
                "prompt_id": prompt_id,
                "choice": choice,
            })
        } else {
            json!({
                "session_id": session_id,
                "choice": choice,
                "request_id": prompt_id,
            })
        };
        self.call_rpc("approval.respond", Some(params)).await
    }

    pub async fn clarify_respond(
        &self,
        session_id: &str,
        execution_generation: i64,
        prompt_id: &str,
        answer: &str,
    ) -> Result<Value> {
        if self.is_session_authority() {
            self.call_rpc(
                "clarify.respond",
                Some(json!({
                    "session_id": session_id,
                    "execution_generation": execution_generation,
                    "prompt_id": prompt_id,
                    "answer": answer,
                })),
            )
            .await
        } else {
            self.call_rpc(
                "clarify.lock",
                Some(json!({
                    "request_id": prompt_id,
                    "question_id": prompt_id,
                    "answer": answer,
                })),
            )
            .await
        }
    }

    pub async fn send_message(&self, session_id: Option<&str>, text: &str) -> Result<Value> {
        let mut params = Map::new();
        params.insert("text".to_string(), Value::String(text.to_string()));
        if let Some(sid) = session_id {
            params.insert("session_id".to_string(), Value::String(sid.to_string()));
        }
        self.call_rpc("message.send", Some(Value::Object(params)))
            .await
    }

    pub async fn respond_server_request(&self, request_id: &str, result: Value) -> Result<()> {
        if !self.is_connected() {
            return Err(HermesError::Disconnected);
        }
        let line = ServerPromptResponse::new(request_id, result).to_ndjson_line()?;
        self.send_raw_text(line).await
    }

    pub async fn session_transcript(
        &self,
        session_id: &str,
        cursor: Option<&str>,
        limit: Option<u32>,
    ) -> Result<TranscriptPage> {
        let mut params = Map::new();
        params.insert(
            "session_id".to_string(),
            Value::String(session_id.to_string()),
        );
        if let Some(cur) = cursor {
            params.insert("cursor".to_string(), Value::String(cur.to_string()));
        }
        if let Some(lim) = limit {
            params.insert("limit".to_string(), Value::from(lim));
        }
        let value = self
            .call_rpc("session.transcript", Some(Value::Object(params)))
            .await?;
        let encoded_len = serde_json::to_vec(&value).map(|b| b.len()).unwrap_or(0);
        if encoded_len > MAX_TRANSCRIPT_PAGE_BYTES {
            return Err(HermesError::Protocol(format!(
                "transcript page exceeded {} bytes limit",
                MAX_TRANSCRIPT_PAGE_BYTES
            )));
        }
        serde_json::from_value(value).map_err(|err| {
            HermesError::Protocol(format!("invalid session.transcript result: {err}"))
        })
    }

    pub async fn subagent_list(&self) -> Result<Vec<SubagentInfo>> {
        let value = self.call_rpc("subagent.list", None).await?;
        let list_val = value.get("subagents").cloned().unwrap_or(value);
        serde_json::from_value(list_val)
            .map_err(|err| HermesError::Protocol(format!("invalid subagent.list result: {err}")))
    }

    pub async fn subagent_tail(&self, subagent_id: &str) -> Result<Value> {
        self.call_rpc("subagent.tail", Some(json!({ "subagent_id": subagent_id })))
            .await
    }

    pub async fn subagent_steer(&self, subagent_id: &str, message: &str) -> Result<Value> {
        self.call_rpc(
            "subagent.steer",
            Some(json!({ "subagent_id": subagent_id, "message": message })),
        )
        .await
    }

    pub async fn subagent_interrupt(&self, subagent_id: &str) -> Result<Value> {
        self.call_rpc(
            "subagent.interrupt",
            Some(json!({ "subagent_id": subagent_id })),
        )
        .await
    }
}
