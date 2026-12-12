//! Conversation opening, history loading, and unified messaging for `HomiesEngine`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use uuid::Uuid;

use crate::dto_commands::AttachmentInput;
use crate::dto_views::RoomTransportKind;
use crate::engine::HomiesEngine;
use crate::engine_config::norm_opt;
use crate::error::{CoreError, CoreResult};
use crate::instance_identity::direct_conversation_key;
use crate::state::DirectChatRecord;
use crate::store::ConversationPref;
use crate::store_intents::{
    OutboundIntent, OutboundIntentKind, OutboundIntentPayload, OutboundIntentStatus,
};

/// Inputs for dispatching a 1:1 or group message through [`HomiesEngine`].
pub(crate) struct SendMessageInput<'a> {
    pub conversation_id: &'a str,
    pub text: &'a str,
    pub thread_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub reasoning_effort: Option<&'a str>,
    pub attachments: &'a [AttachmentInput],
    pub intent_id: Option<&'a str>,
}

impl HomiesEngine {
    pub(crate) async fn open_conversation(&self, conversation_id: &str) -> CoreResult<()> {
        let conversation_id = {
            let mut st = self.state.write().await;
            let resolved = st.resolve_direct_id(conversation_id);
            st.open_conversation_id = Some(resolved.clone());
            resolved
        };
        if conversation_id.starts_with("room:") {
            self.sync_room_messages(&conversation_id).await?;
        } else {
            self.load_direct_history(&conversation_id, false).await?;
        }
        Ok(())
    }

    pub(crate) async fn load_more_messages(&self, conversation_id: &str) -> CoreResult<()> {
        if conversation_id.starts_with("room:") {
            return self.sync_room_messages(conversation_id).await;
        }
        self.load_direct_history(conversation_id, true).await
    }

    pub(crate) async fn create_direct_chat(
        &self,
        gateway_id: &str,
        profile: Option<&str>,
        title: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
        intent_id: Option<&str>,
    ) -> CoreResult<()> {
        let request_id = norm_opt(intent_id).unwrap_or_else(|| Uuid::new_v4().to_string());
        let Some(_flight) = self.try_claim_intent(&request_id) else {
            return Ok(());
        };
        if let Some(existing) = self.load_intent_record(&request_id).await? {
            if !existing.payload.status.is_open() {
                return Ok(());
            }
        }
        let mut intent = OutboundIntent {
            intent_id: request_id.clone(),
            kind: OutboundIntentKind::SessionCreate,
            conversation_id: format!("pending:create:{gateway_id}"),
            payload: OutboundIntentPayload {
                status: OutboundIntentStatus::Submitting,
                gateway_id: Some(gateway_id.to_string()),
                wire_id: request_id,
                profile: norm_opt(profile),
                model: norm_opt(model),
                reasoning_effort: norm_opt(reasoning_effort),
                text: norm_opt(title).unwrap_or_default(),
                ..Default::default()
            },
            updated_at: now_secs(),
        };
        self.persist_intent(&intent).await?;
        self.execute_create_direct_chat(&mut intent).await
    }

    pub(crate) async fn execute_create_direct_chat(
        &self,
        intent: &mut OutboundIntent,
    ) -> CoreResult<()> {
        let gateway_id = intent.payload.gateway_id.clone().unwrap_or_default();
        let request_id = intent.payload.wire_id.clone();
        let profile = intent.payload.profile.clone();
        let title = norm_opt(Some(&intent.payload.text));
        let model = intent.payload.model.clone();
        let reasoning_effort = intent.payload.reasoning_effort.clone();

        // Create through the canonical alias so the new chat's events arrive on its I/O alias.
        let io_gateway = self.canonical_gateway_id(&gateway_id).await;
        let ws = match self.clone_ws(&io_gateway).await {
            Ok(ws) => ws,
            Err(err) => {
                intent.payload.status = OutboundIntentStatus::FailedPreAdmission;
                intent.payload.failure_reason = Some(err.to_string());
                intent.payload.failure_retryable = Some(true);
                intent.updated_at = now_secs();
                self.persist_intent(intent).await?;
                return Err(err);
            }
        };
        let res = match ws
            .session_create(
                Some(&request_id),
                title.as_deref(),
                profile.as_deref(),
                model.as_deref(),
                reasoning_effort.as_deref(),
            )
            .await
        {
            Ok(res) => res,
            Err(err) => {
                intent.payload.status = OutboundIntentStatus::FailedPreAdmission;
                intent.payload.failure_reason = Some(err.to_string());
                intent.payload.failure_retryable = Some(true);
                intent.updated_at = now_secs();
                self.persist_intent(intent).await?;
                return Err(CoreError::Hermes(err));
            }
        };
        let runtime_sid = res
            .get("session_id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                CoreError::InvalidCommand("session.create returned no session_id".into())
            })?
            .to_string();
        let stored_sid = res
            .get("stored_session_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&runtime_sid)
            .to_string();
        let chat_title = title.unwrap_or_else(|| format!("{gateway_id} Chat"));
        let conv_id = {
            let mut st = self.state.write().await;
            let conv_id = direct_conversation_key(&st.gateways, &io_gateway, &stored_sid);
            st.direct_chats.entry(conv_id.clone()).or_insert_with(|| {
                let mut chat =
                    DirectChatRecord::new(&conv_id, &io_gateway, &stored_sid, &chat_title);
                chat.runtime_session_id = Some(runtime_sid);
                chat.profile = profile;
                chat.model = model;
                chat.reasoning_effort = reasoning_effort;
                chat.updated_at = now_secs();
                chat
            });
            st.open_conversation_id = Some(conv_id.clone());
            conv_id
        };
        intent.conversation_id = conv_id.clone();
        intent.payload.status = OutboundIntentStatus::Completed;
        intent.payload.failure_reason = None;
        intent.payload.failure_retryable = None;
        intent.updated_at = now_secs();
        self.persist_intent(intent).await?;

        let _ = self.sync_one_gateway(&io_gateway).await;
        self.state.write().await.open_conversation_id = Some(conv_id);
        Ok(())
    }

    pub(crate) async fn send_message(&self, input: SendMessageInput<'_>) -> CoreResult<()> {
        let clean = input.text.trim();
        if clean.is_empty() && input.attachments.is_empty() {
            return Err(CoreError::InvalidCommand(
                "message text must not be empty".to_string(),
            ));
        }
        let intent_id = norm_opt(input.intent_id).unwrap_or_else(|| Uuid::new_v4().to_string());
        let Some(_flight) = self.try_claim_intent(&intent_id) else {
            return Ok(());
        };

        if input.conversation_id.starts_with("room:") {
            if !input.attachments.is_empty() {
                return Err(CoreError::InvalidCommand(
                    "attachments are not supported in group chats yet".to_string(),
                ));
            }
            return self
                .send_group_message(input.conversation_id, clean, input.thread_id, &intent_id)
                .await;
        }

        let existing = self.load_intent_record(&intent_id).await?;
        if let Some(ref record) = existing {
            match record.payload.status {
                OutboundIntentStatus::Queued
                | OutboundIntentStatus::Admitted
                | OutboundIntentStatus::Completed
                | OutboundIntentStatus::Cancelled => return Ok(()),
                OutboundIntentStatus::FailedPartial => {
                    return Err(CoreError::InvalidCommand(
                        "turn produced partial side effects; start a new prompt to retry".into(),
                    ));
                }
                OutboundIntentStatus::Submitting
                | OutboundIntentStatus::FailedPreAdmission
                | OutboundIntentStatus::FailedUnprocessed => {}
            }
        }

        let target = self.direct_target(input.conversation_id).await?;
        let conv_id = target.conversation_id.clone();
        let submission_id = existing
            .as_ref()
            .map(|r| r.payload.wire_id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| intent_id.clone());

        let stored = match existing
            .as_ref()
            .filter(|r| !r.payload.attachments.is_empty())
        {
            Some(prev) => prev.payload.attachments.clone(),
            None => self.store_outgoing_attachments(input.attachments).await?,
        };

        let mut intent = OutboundIntent {
            intent_id,
            kind: OutboundIntentKind::DirectSend,
            conversation_id: conv_id.clone(),
            payload: OutboundIntentPayload {
                status: OutboundIntentStatus::Submitting,
                gateway_id: Some(target.gateway_id.clone()),
                wire_id: submission_id,
                admission_id: existing
                    .as_ref()
                    .and_then(|r| r.payload.admission_id.clone()),
                text: clean.to_string(),
                thread_id: None,
                profile: target.profile.clone(),
                model: norm_opt(input.model),
                reasoning_effort: norm_opt(input.reasoning_effort),
                attachments: stored,
                failure_reason: None,
                failure_retryable: None,
                partial_side_effects: false,
                retry_of_admission_id: existing
                    .as_ref()
                    .and_then(|r| r.payload.retry_of_admission_id.clone()),
            },
            updated_at: now_secs(),
        };
        // Persist the outbound intent before any gateway RPC so retries and restarts stay safe.
        self.persist_intent(&intent).await?;
        self.stage_optimistic_direct_row(&conv_id, &intent).await;
        self.set_conversation_draft(&conv_id, "").await?;
        self.emit_state().await;

        self.submit_direct_intent(&target, &mut intent).await
    }

    pub(crate) async fn stop_conversation(&self, conversation_id: &str) -> CoreResult<()> {
        if conversation_id.starts_with("room:") {
            let rid = conversation_id
                .strip_prefix("room:")
                .unwrap_or(conversation_id);
            let room = self
                .state
                .read()
                .await
                .rooms
                .iter()
                .find(|r| r.room_id == rid)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("group '{rid}' not found")))?;
            if room.transport == RoomTransportKind::HostRpc {
                let ws = self.clone_ws(&room.primary_gateway_id).await?;
                let _ = ws.groups_stop(rid, None, None).await?;
                let _ = self.sync_room_messages(conversation_id).await;
            }
            return Ok(());
        }

        let target = self.direct_target(conversation_id).await?;
        let sid = target
            .runtime_session_id
            .as_deref()
            .unwrap_or(&target.session_id);
        let ws = self.clone_ws(&target.gateway_id).await?;
        let _ = ws
            .session_interrupt(sid, target.execution_generation, target.profile.as_deref())
            .await?;
        Ok(())
    }

    pub(crate) async fn toggle_pref(
        &self,
        conversation_id: &str,
        pin: Option<bool>,
        archive: Option<bool>,
    ) -> CoreResult<()> {
        let pref = {
            let mut st = self.state.write().await;
            let conversation_id = st.resolve_direct_id(conversation_id);
            let entry =
                st.prefs
                    .entry(conversation_id.clone())
                    .or_insert_with(|| ConversationPref {
                        conversation_id,
                        is_pinned: false,
                        is_archived: false,
                    });
            if let Some(p) = pin {
                entry.is_pinned = p;
            }
            if let Some(a) = archive {
                entry.is_archived = a;
            }
            entry.clone()
        };
        self.store
            .lock()
            .expect("store lock")
            .save_conversation_pref(&pref)?;
        Ok(())
    }

    pub(crate) async fn set_conversation_draft(
        &self,
        conversation_id: &str,
        text: &str,
    ) -> CoreResult<()> {
        let conversation_id = {
            let mut st = self.state.write().await;
            let conversation_id = st.resolve_direct_id(conversation_id);
            if text.is_empty() {
                st.drafts_text.remove(&conversation_id);
            } else {
                st.drafts_text
                    .insert(conversation_id.clone(), text.to_string());
            }
            conversation_id
        };
        self.store
            .lock()
            .expect("store lock")
            .save_draft(&conversation_id, text)?;
        Ok(())
    }
}

pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "engine_messaging_test.rs"]
mod tests;
