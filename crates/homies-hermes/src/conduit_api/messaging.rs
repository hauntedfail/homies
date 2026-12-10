//! Transcript pages, live steps, and the waiting queue (clarify and approval).

use serde_json::{json, Value};

use crate::auth::GatewayHttpClient;
use crate::conduit_types::{ConduitCapabilities, WaitingResponse};
use crate::error::Result;

use super::{profile_query, query_refs, BASE};

impl GatewayHttpClient {
    pub async fn get_capabilities(&self) -> Result<ConduitCapabilities> {
        self.get_json(&format!("{BASE}/capabilities"), &[]).await
    }

    /// Read one transcript page. `order` is `"latest"` (newest page, offset from the tail) or
    /// `"oldest"`; `None` keeps the gateway default for an explicit limit (oldest first).
    pub async fn post_history_page(
        &self,
        session_id: &str,
        limit: u32,
        offset: u32,
        order: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({
            "session_id": session_id,
            "limit": limit,
            "offset": offset,
        });
        if let Some(order) = order {
            body["order"] = Value::String(order.to_string());
        }
        match self
            .post_json::<Value, _>(&format!("{BASE}/sessions/history-page"), &[], &body)
            .await
        {
            Ok(val) => Ok(val),
            Err(_) => {
                let lim_str = limit.to_string();
                let off_str = offset.to_string();
                let mut query = vec![("limit", lim_str.as_str()), ("offset", off_str.as_str())];
                if let Some(order) = order {
                    query.push(("order", order));
                }
                self.get_json(&format!("/api/sessions/{session_id}/messages"), &query)
                    .await
            }
        }
    }

    pub async fn post_latest_preview(&self, session_ids: &[String]) -> Result<Value> {
        let body = json!({ "ids": session_ids });
        self.post_json(&format!("{BASE}/sessions/latest-preview"), &[], &body)
            .await
    }

    pub async fn get_live_steps(&self, profile: Option<&str>) -> Result<Value> {
        let query = profile_query("profile", profile);
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/live-steps"), &refs).await
    }

    pub async fn get_waiting(&self, profile: Option<&str>) -> Result<WaitingResponse> {
        let query = profile_query("profile", profile);
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/waiting"), &refs).await
    }

    pub async fn answer_waiting_clarify(
        &self,
        request_id: &str,
        question_id: &str,
        answer: &str,
    ) -> Result<Value> {
        let body = json!({
            "request_id": request_id,
            "question_id": question_id,
            "answer": answer,
        });
        self.post_json(&format!("{BASE}/waiting/answer"), &[], &body)
            .await
    }

    pub async fn answer_waiting_approval(
        &self,
        session_id: &str,
        choice: &str,
        command_sha: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({
            "session_id": session_id,
            "choice": choice,
        });
        if let Some(sha) = command_sha {
            body["command_sha"] = Value::String(sha.to_string());
        }
        self.post_json(&format!("{BASE}/waiting/approval"), &[], &body)
            .await
    }

    /// Answer whatever Hermes waits on in a chat through the calls route: an
    /// approval (`choice`), a clarify (`answer`), or a room wait. Unlike
    /// `/waiting/approval` this is not limited to approvals whose notification
    /// showed the command, so a desktop chat client can answer its own chat.
    pub async fn answer_call_waiting(
        &self,
        session_id: &str,
        choice: Option<&str>,
        answer: Option<&str>,
        reason: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({ "session_id": session_id });
        if let Some(choice) = choice {
            body["choice"] = Value::String(choice.to_string());
        }
        if let Some(answer) = answer {
            body["answer"] = Value::String(answer.to_string());
        }
        if let Some(reason) = reason {
            body["reason"] = Value::String(reason.to_string());
        }
        self.post_json(&format!("{BASE}/calls/waiting/answer"), &[], &body)
            .await
    }
}
