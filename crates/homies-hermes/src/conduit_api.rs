//! Typed HTTP wrappers for the `conduit_push` Hermes plugin API.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::auth::GatewayHttpClient;
use crate::calls_api::{call_outcome_body, call_presence_body};
use crate::conduit_types::{
    ConduitCapabilities, ConduitLink, CreateLinkInviteResponse, DraftMemberInput, LinksResponse,
    OwnBotsResponse, RoomApprovalItem, RoomCopy, RoomCopyLogResponse, RoomDraft, RoomInvite,
    RoomsIdentity, RoomsSetupState, WaitingResponse,
};
use crate::error::Result;

const BASE: &str = "/api/plugins/conduit_push";

impl GatewayHttpClient {
    /// Calls that went out or settled after `after` (the `now` of the previous answer).
    pub async fn get_call_rings(&self, after: Option<f64>) -> Result<Value> {
        let after = after.map(|value| value.to_string());
        let query = after.as_deref().map(|value| ("after", value));
        self.get_json(&format!("{BASE}/calls/rings"), query.as_slice())
            .await
    }

    /// Mark the user as in a live call for `hold_s` more seconds; `0` releases it.
    pub async fn put_call_presence(&self, hold_s: u64) -> Result<Value> {
        self.put_json(
            &format!("{BASE}/calls/presence"),
            &[],
            &call_presence_body(hold_s),
        )
        .await
    }

    /// Report that the user declined or missed call `call_id`, `age_s` seconds ago.
    pub async fn post_call_outcome(
        &self,
        call_id: &str,
        session_ids: &[String],
        outcome: &str,
        title: &str,
        reason: &str,
        age_s: f64,
    ) -> Result<Value> {
        let body = call_outcome_body(call_id, session_ids, outcome, title, reason, age_s)?;
        self.post_json(&format!("{BASE}/calls/outcomes"), &[], &body)
            .await
    }

    /// Ring a test call on the paired devices.
    pub async fn post_call_test(&self) -> Result<Value> {
        self.post_json(&format!("{BASE}/calls/test"), &[], &json!({}))
            .await
    }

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

    pub async fn get_rooms_setup(&self, profile: Option<&str>) -> Result<RoomsSetupState> {
        let query = profile_query("conduit_profile", profile);
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/rooms/setup"), &refs).await
    }

    pub async fn post_rooms_setup(
        &self,
        profile: Option<&str>,
        interrupt: bool,
    ) -> Result<RoomsSetupState> {
        let query = profile_query("conduit_profile", profile);
        let refs = query_refs(&query);
        let body = json!({
            "ceiling": Value::Null,
            "mcp_servers": Value::Null,
            "interrupt": interrupt,
        });
        self.post_json(&format!("{BASE}/rooms/setup"), &refs, &body)
            .await
    }

    pub async fn get_rooms_identity(&self) -> Result<RoomsIdentity> {
        self.get_json(&format!("{BASE}/rooms/identity"), &[]).await
    }

    pub async fn get_rooms_links(&self) -> Result<LinksResponse> {
        self.get_json(&format!("{BASE}/rooms/links"), &[]).await
    }

    pub async fn create_link_invite(&self, name: &str) -> Result<CreateLinkInviteResponse> {
        let body = json!({ "name": name });
        self.post_json(&format!("{BASE}/rooms/links/invites"), &[], &body)
            .await
    }

    pub async fn accept_link_invite(&self, url: &str, name: &str) -> Result<ConduitLink> {
        let body = json!({ "url": url, "name": name });
        let val: Value = self
            .post_json(&format!("{BASE}/rooms/links"), &[], &body)
            .await?;
        let link_val = val.get("link").cloned().unwrap_or(val);
        serde_json::from_value(link_val)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid link: {err}")))
    }

    pub async fn delete_link(&self, link_id: &str) -> Result<Value> {
        self.delete_json(&format!("{BASE}/rooms/links"), &[("link_id", link_id)])
            .await
    }

    pub async fn set_link_own(&self, link_id: &str, own: bool) -> Result<ConduitLink> {
        let body = json!({ "link_id": link_id, "own": own });
        let val: Value = self
            .put_json(&format!("{BASE}/rooms/links/own"), &[], &body)
            .await?;
        let link_val = val.get("link").cloned().unwrap_or(val);
        serde_json::from_value(link_val)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid link: {err}")))
    }

    pub async fn get_rooms_own_bots(&self) -> Result<OwnBotsResponse> {
        self.get_json(&format!("{BASE}/rooms/own-bots"), &[]).await
    }

    pub async fn get_rooms_drafts(&self) -> Result<Vec<RoomDraft>> {
        let val: Value = self.get_json(&format!("{BASE}/rooms/drafts"), &[]).await?;
        let arr = val.get("drafts").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(arr)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid drafts: {err}")))
    }

    pub async fn create_room_draft(
        &self,
        profile: Option<&str>,
        name: &str,
        agents: &[DraftMemberInput],
        links: &[String],
        bring: Option<&HashMap<String, Vec<String>>>,
    ) -> Result<RoomDraft> {
        let query = profile_query("conduit_profile", profile);
        let refs = query_refs(&query);
        let mut body = json!({
            "name": name,
            "agents": agents,
            "links": links,
        });
        if let Some(b) = bring {
            if !b.is_empty() {
                body["bring"] = serde_json::to_value(b).unwrap_or(Value::Null);
            }
        }
        let val: Value = self
            .post_json(&format!("{BASE}/rooms/drafts"), &refs, &body)
            .await?;
        let draft_val = val.get("draft").cloned().unwrap_or(val);
        serde_json::from_value(draft_val)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid draft: {err}")))
    }

    pub async fn start_room_draft(&self, room_id: &str) -> Result<RoomDraft> {
        let body = json!({ "room_id": room_id });
        let val: Value = self
            .post_json(&format!("{BASE}/rooms/drafts/start"), &[], &body)
            .await?;
        let draft_val = val.get("draft").cloned().unwrap_or(val);
        serde_json::from_value(draft_val)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid draft: {err}")))
    }

    pub async fn delete_room_draft(&self, room_id: &str) -> Result<Value> {
        self.delete_json(&format!("{BASE}/rooms/drafts"), &[("room_id", room_id)])
            .await
    }

    pub async fn remove_draft_member(&self, room_id: &str, member: &str) -> Result<Value> {
        let body = json!({ "room_id": room_id, "member": member });
        self.post_json(&format!("{BASE}/rooms/drafts/remove"), &[], &body)
            .await
    }

    pub async fn get_rooms_invites(&self) -> Result<Vec<RoomInvite>> {
        let val: Value = self.get_json(&format!("{BASE}/rooms/invites"), &[]).await?;
        let arr = val.get("invites").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(arr)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid invites: {err}")))
    }

    pub async fn answer_room_invite(
        &self,
        link: &str,
        room_id: &str,
        agents: &[DraftMemberInput],
        just_me: bool,
    ) -> Result<RoomInvite> {
        let body = json!({
            "link": link,
            "room_id": room_id,
            "agents": agents,
            "just_me": just_me,
        });
        let val: Value = self
            .post_json(&format!("{BASE}/rooms/invites/answer"), &[], &body)
            .await?;
        let inv_val = val.get("invite").cloned().unwrap_or(val);
        serde_json::from_value(inv_val)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid invite: {err}")))
    }

    pub async fn leave_room(
        &self,
        link: &str,
        room_id: &str,
        agents: Option<&[String]>,
    ) -> Result<Value> {
        let body = json!({
            "link": link,
            "room_id": room_id,
            "agents": agents,
        });
        self.post_json(&format!("{BASE}/rooms/leave"), &[], &body)
            .await
    }

    pub async fn get_rooms_people(&self, room_id: &str) -> Result<Value> {
        self.get_json(&format!("{BASE}/rooms/people"), &[("room_id", room_id)])
            .await
    }

    pub async fn get_rooms_copies(&self) -> Result<Vec<RoomCopy>> {
        let val: Value = self.get_json(&format!("{BASE}/rooms/copies"), &[]).await?;
        let arr = val.get("copies").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(arr)
            .map_err(|err| crate::error::HermesError::Protocol(format!("invalid copies: {err}")))
    }

    pub async fn get_room_copy_log(
        &self,
        room_id: &str,
        since_seq: i64,
        limit: u32,
    ) -> Result<RoomCopyLogResponse> {
        let seq_s = since_seq.to_string();
        let lim_s = limit.to_string();
        self.get_json(
            &format!("{BASE}/rooms/copies/log"),
            &[
                ("room_id", room_id),
                ("since_seq", &seq_s),
                ("limit", &lim_s),
            ],
        )
        .await
    }

    pub async fn delete_room_copy(&self, room_id: &str) -> Result<Value> {
        self.delete_json(&format!("{BASE}/rooms/copies"), &[("room_id", room_id)])
            .await
    }

    pub async fn post_room_copy_message(
        &self,
        room_id: &str,
        event_id: &str,
        text: &str,
    ) -> Result<Value> {
        let body = json!({
            "room_id": room_id,
            "event_id": event_id,
            "text": text,
        });
        self.post_json(&format!("{BASE}/rooms/copies/messages"), &[], &body)
            .await
    }

    pub async fn get_room_copy_messages(&self, room_id: &str) -> Result<Value> {
        self.get_json(
            &format!("{BASE}/rooms/copies/messages"),
            &[("room_id", room_id)],
        )
        .await
    }

    pub async fn get_rooms_approvals(&self) -> Result<Vec<RoomApprovalItem>> {
        let val: Value = self
            .get_json(&format!("{BASE}/rooms/approvals"), &[])
            .await?;
        let arr = val.get("approvals").cloned().unwrap_or_else(|| json!([]));
        serde_json::from_value(arr).map_err(|err| {
            crate::error::HermesError::Protocol(format!("invalid room approvals: {err}"))
        })
    }

    pub async fn answer_room_approval(
        &self,
        run_id: &str,
        request_id: &str,
        choice: &str,
    ) -> Result<Value> {
        let body = json!({
            "run_id": run_id,
            "request_id": request_id,
            "choice": choice,
        });
        self.post_json(&format!("{BASE}/rooms/approvals/answer"), &[], &body)
            .await
    }

    pub async fn get_room_choices(&self, room_id: &str, profile: Option<&str>) -> Result<Value> {
        let mut query = vec![("room_id".to_string(), room_id.to_string())];
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            query.push(("profile".to_string(), p.to_string()));
        }
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/rooms/choices"), &refs).await
    }

    pub async fn put_room_choices(
        &self,
        room_id: &str,
        profile: Option<&str>,
        choices: Value,
    ) -> Result<Value> {
        let mut query = Vec::new();
        if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
            query.push(("profile".to_string(), p.to_string()));
        }
        let refs = query_refs(&query);
        let body = json!({
            "room_id": room_id,
            "choices": choices,
        });
        self.put_json(&format!("{BASE}/rooms/choices"), &refs, &body)
            .await
    }
}

fn profile_query(key: &str, profile: Option<&str>) -> Vec<(String, String)> {
    profile
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| vec![(key.to_string(), p.to_string())])
        .unwrap_or_default()
}

fn query_refs(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}
