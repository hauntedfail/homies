//! Outbound intent persistence, deduplication, direct submit, and group send handling.

use std::collections::HashSet;
use std::sync::Mutex;

use homies_hermes::{PromptAdmission, PromptAttachment, PromptSubmitRequest};
use serde_json::Value;

use crate::dto_views::RoomTransportKind;
use crate::engine::HomiesEngine;
use crate::engine_config::norm_opt;
use crate::engine_history::DirectTarget;
use crate::engine_messaging::now_secs;
use crate::error::{CoreError, CoreResult};
use crate::history_parse::row_message_id;
use crate::instance_identity::direct_conversation_key;
use crate::message_merge::{
    build_optimistic_message, mark_submission_failed, mark_submission_pending,
    mark_submission_sent, next_seq, upsert_message,
};
use crate::store_intents::{
    OutboundIntent, OutboundIntentKind, OutboundIntentPayload, OutboundIntentStatus,
};

/// Synchronous RAII claim preventing concurrent RPC dispatches for the same `intent_id`.
pub(crate) struct IntentFlightGuard<'a> {
    set: &'a Mutex<HashSet<String>>,
    intent_id: String,
}

impl Drop for IntentFlightGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.set.lock() {
            guard.remove(&self.intent_id);
        }
    }
}

/// Derive a deterministic group `event_id` from a client `intent_id`.
pub(crate) fn derive_group_event_id(intent_id: &str) -> String {
    if intent_id.starts_with("u-") {
        intent_id.to_string()
    } else {
        format!("u-{intent_id}")
    }
}

impl HomiesEngine {
    pub(crate) fn try_claim_intent(&self, intent_id: &str) -> Option<IntentFlightGuard<'_>> {
        let mut guard = self
            .in_flight_intents
            .lock()
            .expect("in_flight_intents lock");
        if !guard.insert(intent_id.to_string()) {
            return None;
        }
        Some(IntentFlightGuard {
            set: &self.in_flight_intents,
            intent_id: intent_id.to_string(),
        })
    }

    pub(crate) async fn persist_intent(&self, intent: &OutboundIntent) -> CoreResult<()> {
        self.store.lock().expect("store lock").save_intent(intent)?;
        let mut st = self.state.write().await;
        if intent.payload.status.is_open() {
            st.open_intents
                .insert(intent.intent_id.clone(), intent.clone());
        } else {
            st.open_intents.remove(&intent.intent_id);
        }
        Ok(())
    }

    pub(crate) async fn load_intent_record(
        &self,
        intent_id: &str,
    ) -> CoreResult<Option<OutboundIntent>> {
        if let Some(open) = self.state.read().await.open_intents.get(intent_id).cloned() {
            return Ok(Some(open));
        }
        self.store
            .lock()
            .expect("store lock")
            .load_intent(intent_id)
    }

    /// Adopt `PromptAdmission.session_id` onto the direct chat, re-keying `dm:{owner}:{sid}`
    /// and persisted prefs, drafts, and intents when the durable session id differs.
    pub(crate) async fn adopt_admission_session(
        &self,
        current_conv_id: &str,
        gateway_id: &str,
        durable_sid: &str,
    ) -> CoreResult<String> {
        let durable_sid = durable_sid.trim();
        if durable_sid.is_empty() {
            return Ok(current_conv_id.to_string());
        }
        let (new_conv_id, migration) = {
            let mut st = self.state.write().await;
            let resolved = st.resolve_direct_id(current_conv_id);
            let target_key = direct_conversation_key(&st.gateways, gateway_id, durable_sid);
            if let Some(chat) = st.direct_chats.get_mut(&resolved) {
                chat.session_id = durable_sid.to_string();
            }
            let migration = if target_key != resolved {
                st.adopt_direct_chat(&resolved, &target_key)
            } else {
                None
            };
            (target_key, migration)
        };
        if let Some(m) = migration {
            self.persist_key_migrations(&[m]).await?;
        }
        if new_conv_id != current_conv_id {
            self.store
                .lock()
                .expect("store lock")
                .rekey_intents(current_conv_id, &new_conv_id)?;
            let mut st = self.state.write().await;
            for intent in st.open_intents.values_mut() {
                if intent.conversation_id == current_conv_id {
                    intent.conversation_id = new_conv_id.clone();
                }
            }
        }
        Ok(new_conv_id)
    }

    pub(crate) async fn stage_optimistic_direct_row(&self, conv_id: &str, intent: &OutboundIntent) {
        let mut st = self.state.write().await;
        if let Some(chat) = st.direct_chats.get_mut(conv_id) {
            let ts = now_secs();
            if let Some(ref m) = intent.payload.model {
                chat.model = Some(m.clone());
            }
            if let Some(ref r) = intent.payload.reasoning_effort {
                chat.reasoning_effort = Some(r.clone());
            }
            chat.running = true;
            chat.last_preview = Some(if intent.payload.text.is_empty() {
                "Attachment".to_string()
            } else {
                intent.payload.text.clone()
            });
            chat.updated_at = ts;
            let sub_id = &intent.payload.wire_id;
            if !mark_submission_pending(&mut chat.messages, sub_id) {
                let seq = next_seq(&chat.messages);
                let optimistic = build_optimistic_message(
                    conv_id,
                    &intent.payload.text,
                    sub_id,
                    seq,
                    ts,
                    intent.payload.attachments.clone(),
                );
                upsert_message(&mut chat.messages, optimistic);
            }
        }
    }

    pub(crate) async fn submit_direct_intent(
        &self,
        target: &DirectTarget,
        intent: &mut OutboundIntent,
    ) -> CoreResult<()> {
        let conv_id = target.conversation_id.as_str();
        let submission_id = intent.payload.wire_id.clone();
        let profile = target.profile.as_deref();
        let ws = match self.clone_ws(&target.gateway_id).await {
            Ok(ws) => ws,
            Err(err) => {
                self.record_pre_admission_failure(
                    conv_id,
                    &submission_id,
                    intent,
                    &err.to_string(),
                )
                .await?;
                return Err(err);
            }
        };
        if !intent.payload.attachments.is_empty() && !ws.is_session_authority() {
            let msg = "attachments need a gateway that is the session authority".to_string();
            self.record_pre_admission_failure(conv_id, &submission_id, intent, &msg)
                .await?;
            return Err(CoreError::InvalidCommand(msg));
        }

        let target_sid = if let Some(rt) = target.runtime_session_id.clone() {
            rt
        } else {
            let snap = match ws.session_resume(&target.session_id, profile).await {
                Ok(snap) => snap,
                Err(err) => {
                    let detail = err.to_string();
                    self.record_pre_admission_failure(conv_id, &submission_id, intent, &detail)
                        .await?;
                    return Err(CoreError::Hermes(err));
                }
            };
            let live = snap
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&target.session_id)
                .to_string();
            let gen_val = snap.get("execution_generation").and_then(Value::as_i64);
            if let Some(chat) = self.state.write().await.direct_chats.get_mut(conv_id) {
                chat.runtime_session_id = Some(live.clone());
                chat.needs_resubscribe = false;
                if let Some(gv) = gen_val {
                    chat.execution_generation = gv;
                }
            }
            live
        };

        // `prompt.submit` takes no model or reasoning keys; changed choices go through `config.set`.
        if let Some(m) = intent
            .payload
            .model
            .as_deref()
            .filter(|m| Some(*m) != target.model.as_deref())
        {
            let _ = ws.config_set(Some(&target_sid), "model", m, profile).await;
        }
        if let Some(r) = intent
            .payload
            .reasoning_effort
            .as_deref()
            .filter(|r| Some(*r) != target.reasoning_effort.as_deref())
        {
            let _ = ws
                .config_set(Some(&target_sid), "reasoning", r, profile)
                .await;
        }

        let prompt_files: Vec<PromptAttachment> = intent
            .payload
            .attachments
            .iter()
            .map(|file| PromptAttachment {
                path: file.path.clone(),
                mime: file.mime.clone(),
            })
            .collect();
        let outcome = ws
            .prompt_submit(&PromptSubmitRequest {
                session_id: &target_sid,
                text: &intent.payload.text,
                submission_id: Some(&submission_id),
                profile,
                attachments: &prompt_files,
                queued: false,
                model_override: None,
            })
            .await;
        match outcome {
            Ok(value) => {
                let admission = PromptAdmission::from_value(&value);
                let mut active_conv_id = conv_id.to_string();
                if let Some(durable_sid) = admission.session_id.as_deref() {
                    active_conv_id = self
                        .adopt_admission_session(conv_id, &target.gateway_id, durable_sid)
                        .await?;
                }
                if let Some(chat) = self
                    .state
                    .write()
                    .await
                    .direct_chats
                    .get_mut(&active_conv_id)
                {
                    if let Some(generation) = admission.execution_generation {
                        chat.execution_generation = generation;
                    }
                    mark_submission_sent(
                        &mut chat.messages,
                        &submission_id,
                        admission.admission_id.as_deref(),
                        admission.user_row_id.map(|row| (row_message_id(row), row)),
                    );
                }
                intent.conversation_id = active_conv_id;
                intent.payload.admission_id = admission.admission_id.clone();
                intent.payload.status = if admission.status.as_deref() == Some("queued") {
                    OutboundIntentStatus::Queued
                } else {
                    OutboundIntentStatus::Admitted
                };
                intent.updated_at = now_secs();
                self.persist_intent(intent).await?;
                if admission
                    .status
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case("failed"))
                    && admission.admission_id.is_some()
                {
                    let updated_target = self.direct_target(&intent.conversation_id).await?;
                    self.reconcile_post_admission_failure(&updated_target, &ws, intent)
                        .await?;
                }
                self.emit_state().await;
                Ok(())
            }
            Err(err) => {
                self.record_pre_admission_failure(
                    conv_id,
                    &submission_id,
                    intent,
                    &err.to_string(),
                )
                .await?;
                Err(CoreError::Hermes(err))
            }
        }
    }

    pub(crate) async fn record_pre_admission_failure(
        &self,
        conv_id: &str,
        submission_id: &str,
        intent: &mut OutboundIntent,
        reason: &str,
    ) -> CoreResult<()> {
        if let Some(chat) = self.state.write().await.direct_chats.get_mut(conv_id) {
            mark_submission_failed(&mut chat.messages, submission_id);
            chat.running = false;
        }
        intent.payload.status = OutboundIntentStatus::FailedPreAdmission;
        intent.payload.failure_reason = Some(reason.to_string());
        intent.payload.failure_retryable = Some(true);
        intent.updated_at = now_secs();
        self.persist_intent(intent).await?;
        self.emit_state().await;
        Ok(())
    }

    pub(crate) async fn send_group_message(
        &self,
        conversation_id: &str,
        clean: &str,
        thread_id: Option<&str>,
        intent_id: &str,
    ) -> CoreResult<()> {
        let existing = self.load_intent_record(intent_id).await?;
        if let Some(ref record) = existing {
            if !record.payload.status.is_open() {
                return Ok(());
            }
        }
        let room = {
            let st = self.state.read().await;
            let rid = conversation_id
                .strip_prefix("room:")
                .unwrap_or(conversation_id);
            st.rooms
                .iter()
                .find(|r| r.room_id == rid)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("group '{rid}' not found")))?
        };
        let event_id = existing
            .as_ref()
            .map(|r| r.payload.wire_id.clone())
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| derive_group_event_id(intent_id));
        let tid = existing
            .as_ref()
            .and_then(|r| r.payload.thread_id.clone())
            .or_else(|| norm_opt(thread_id))
            .unwrap_or_else(|| format!("thr-{intent_id}"));

        let mut intent = OutboundIntent {
            intent_id: intent_id.to_string(),
            kind: OutboundIntentKind::GroupSend,
            conversation_id: conversation_id.to_string(),
            payload: OutboundIntentPayload {
                status: OutboundIntentStatus::Submitting,
                gateway_id: Some(room.primary_gateway_id.clone()),
                wire_id: event_id.clone(),
                text: clean.to_string(),
                thread_id: Some(tid.clone()),
                ..Default::default()
            },
            updated_at: now_secs(),
        };
        // Persist before any group RPC so retries reuse the same `u-{intent_id}` event id.
        self.persist_intent(&intent).await?;

        let send_res: CoreResult<()> = match room.transport {
            RoomTransportKind::HostRpc => {
                let ws = self.clone_ws(&room.primary_gateway_id).await?;
                ws.groups_send(&room.room_id, Some(&event_id), clean, &tid, None)
                    .await
                    .map(|_| ())
                    .map_err(CoreError::Hermes)
            }
            RoomTransportKind::MemberCopy => {
                let http = self.clone_http(&room.primary_gateway_id).await?;
                http.post_room_copy_message(&room.room_id, &event_id, clean)
                    .await
                    .map(|_| ())
                    .map_err(CoreError::Hermes)
            }
            _ => {
                let msg = room
                    .subject_mismatch_notice
                    .unwrap_or_else(|| "Group is still starting; cannot send yet".to_string());
                Err(CoreError::InvalidCommand(msg))
            }
        };

        if let Err(err) = send_res {
            intent.payload.status = OutboundIntentStatus::FailedPreAdmission;
            intent.payload.failure_reason = Some(err.to_string());
            intent.payload.failure_retryable = Some(true);
            intent.updated_at = now_secs();
            self.persist_intent(&intent).await?;
            return Err(err);
        }

        intent.payload.status = OutboundIntentStatus::Completed;
        intent.payload.failure_reason = None;
        intent.payload.failure_retryable = None;
        intent.updated_at = now_secs();
        self.persist_intent(&intent).await?;
        self.set_conversation_draft(conversation_id, "").await?;
        let _ = self.sync_room_messages(conversation_id).await;
        Ok(())
    }
}
