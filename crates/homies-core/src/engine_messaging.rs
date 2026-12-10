//! Conversation opening, history loading, and unified messaging for `HomiesEngine`.

use std::time::{SystemTime, UNIX_EPOCH};

use homies_hermes::{PromptAdmission, PromptAttachment, PromptSubmitRequest};
use serde_json::Value;
use uuid::Uuid;

use crate::dto_commands::AttachmentInput;
use crate::dto_views::RoomTransportKind;
use crate::engine::HomiesEngine;
use crate::engine_config::norm_opt;
use crate::error::{CoreError, CoreResult};
use crate::history_parse::row_message_id;
use crate::instance_identity::direct_conversation_key;
use crate::message_merge::{
    build_optimistic_message, mark_submission_failed, mark_submission_sent, next_seq,
    upsert_message,
};
use crate::state::DirectChatRecord;
use crate::store::ConversationPref;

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
    ) -> CoreResult<()> {
        // Create through the canonical alias so the new chat's events arrive on its I/O alias.
        let io_gateway = self.canonical_gateway_id(gateway_id).await;
        let ws = self.clone_ws(&io_gateway).await?;
        let res = ws
            .session_create(title, profile, model, reasoning_effort)
            .await?;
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
        let chat_title = norm_opt(title).unwrap_or_else(|| format!("{gateway_id} Chat"));
        let conv_id = {
            let mut st = self.state.write().await;
            let conv_id = direct_conversation_key(&st.gateways, &io_gateway, &stored_sid);
            st.direct_chats.entry(conv_id.clone()).or_insert_with(|| {
                let mut chat =
                    DirectChatRecord::new(&conv_id, &io_gateway, &stored_sid, &chat_title);
                chat.runtime_session_id = Some(runtime_sid);
                chat.profile = norm_opt(profile);
                chat.model = norm_opt(model);
                chat.reasoning_effort = norm_opt(reasoning_effort);
                chat.updated_at = now_secs();
                chat
            });
            st.open_conversation_id = Some(conv_id.clone());
            conv_id
        };
        let _ = self.sync_one_gateway(&io_gateway).await;
        self.state.write().await.open_conversation_id = Some(conv_id);
        Ok(())
    }

    pub(crate) async fn send_message(
        &self,
        conversation_id: &str,
        text: &str,
        thread_id: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
        attachments: &[AttachmentInput],
    ) -> CoreResult<()> {
        let clean = text.trim();
        if clean.is_empty() && attachments.is_empty() {
            return Err(CoreError::InvalidCommand(
                "message text must not be empty".to_string(),
            ));
        }

        if conversation_id.starts_with("room:") {
            if !attachments.is_empty() {
                return Err(CoreError::InvalidCommand(
                    "attachments are not supported in group chats yet".to_string(),
                ));
            }
            return self
                .send_group_message(conversation_id, clean, thread_id)
                .await;
        }

        let requested_model = norm_opt(model);
        let requested_effort = norm_opt(reasoning_effort);
        let target = self.direct_target(conversation_id).await?;
        let conv_id = target.conversation_id.as_str();
        let profile = target.profile.as_deref();
        let ws = self.clone_ws(&target.gateway_id).await?;
        if !attachments.is_empty() && !ws.is_session_authority() {
            return Err(CoreError::InvalidCommand(
                "attachments need a gateway that is the session authority".to_string(),
            ));
        }
        let target_sid = if let Some(rt) = target.runtime_session_id.clone() {
            rt
        } else {
            let snap = ws.session_resume(&target.session_id, profile).await?;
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

        // `prompt.submit` takes no model or reasoning keys; a changed choice goes through
        // `config.set` on the session before the turn is submitted.
        if let Some(m) = requested_model
            .as_deref()
            .filter(|m| Some(*m) != target.model.as_deref())
        {
            let _ = ws.config_set(Some(&target_sid), "model", m, profile).await;
        }
        if let Some(r) = requested_effort
            .as_deref()
            .filter(|r| Some(*r) != target.reasoning_effort.as_deref())
        {
            let _ = ws
                .config_set(Some(&target_sid), "reasoning", r, profile)
                .await;
        }

        let stored = self.store_outgoing_attachments(attachments).await?;
        let prompt_files: Vec<PromptAttachment> = stored
            .iter()
            .map(|file| PromptAttachment {
                path: file.path.clone(),
                mime: file.mime.clone(),
            })
            .collect();
        let submission_id = Uuid::new_v4().to_string();
        {
            let mut st = self.state.write().await;
            if let Some(chat) = st.direct_chats.get_mut(conv_id) {
                let ts = now_secs();
                if let Some(m) = requested_model {
                    chat.model = Some(m);
                }
                if let Some(r) = requested_effort {
                    chat.reasoning_effort = Some(r);
                }
                chat.running = true;
                chat.last_preview = Some(if clean.is_empty() {
                    "Attachment".to_string()
                } else {
                    clean.to_string()
                });
                chat.updated_at = ts;
                let seq = next_seq(&chat.messages);
                let optimistic =
                    build_optimistic_message(conv_id, clean, &submission_id, seq, ts, stored);
                upsert_message(&mut chat.messages, optimistic);
            }
        }
        self.set_conversation_draft(conv_id, "").await?;
        self.emit_state().await;

        let outcome = ws
            .prompt_submit(&PromptSubmitRequest {
                session_id: &target_sid,
                text: clean,
                submission_id: Some(&submission_id),
                profile,
                attachments: &prompt_files,
            })
            .await;
        if let Some(chat) = self.state.write().await.direct_chats.get_mut(conv_id) {
            match &outcome {
                Ok(value) => {
                    let admission = PromptAdmission::from_value(value);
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
                Err(_) => {
                    // The message stays visible, marked failed, so the user can see and retry it.
                    mark_submission_failed(&mut chat.messages, &submission_id);
                    chat.running = false;
                }
            }
        }
        self.emit_state().await;
        outcome.map(|_| ()).map_err(CoreError::Hermes)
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
            .session_interrupt(sid, target.execution_generation, None)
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

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
