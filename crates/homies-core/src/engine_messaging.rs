//! Conversation opening, history loading, and unified messaging for `HomiesEngine`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use uuid::Uuid;

use crate::dto_views::{RoomTransportKind, UnifiedMessage};
use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};
use crate::state::{parse_history_row, DirectChatRecord};
use crate::store::ConversationPref;

fn normalize_opt(opt: Option<&str>) -> Option<String> {
    opt.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl HomiesEngine {
    pub(crate) async fn open_conversation(&self, conversation_id: &str) -> CoreResult<()> {
        {
            self.state.write().await.open_conversation_id = Some(conversation_id.to_string());
        }
        if conversation_id.starts_with("room:") {
            self.sync_room_messages(conversation_id).await?;
        } else {
            self.load_direct_history(conversation_id, false).await?;
        }
        Ok(())
    }

    pub(crate) async fn load_more_messages(&self, conversation_id: &str) -> CoreResult<()> {
        if conversation_id.starts_with("room:") {
            return self.sync_room_messages(conversation_id).await;
        }
        self.load_direct_history(conversation_id, true).await
    }

    async fn load_direct_history(&self, conv_id: &str, append_older: bool) -> CoreResult<()> {
        let (gw_id, sid, profile, offset) = {
            let st = self.state.read().await;
            let chat = st.direct_chats.get(conv_id).ok_or_else(|| {
                CoreError::NotFound(format!("conversation '{conv_id}' not found"))
            })?;
            let off = if append_older {
                chat.messages.len() as u32
            } else {
                0
            };
            (
                chat.gateway_id.clone(),
                chat.session_id.clone(),
                chat.profile.clone(),
                off,
            )
        };

        let http = self.clone_http(&gw_id).await?;
        let ws = self.clone_ws(&gw_id).await?;
        let mut got_resume_msgs = false;

        if let Ok(snap) = ws.session_resume(&sid, profile.as_deref()).await {
            let live_sid = snap
                .get("session_id")
                .and_then(Value::as_str)
                .map(str::to_string);
            let gen_val = snap.get("execution_generation").and_then(Value::as_i64);
            let mut resumed_msgs = Vec::new();
            if !append_older {
                if let Some(rows) = snap.get("messages").and_then(Value::as_array) {
                    for (idx, row) in rows.iter().enumerate() {
                        if let Some(msg) = parse_history_row(conv_id, (idx as i64) + 1, row) {
                            resumed_msgs.push(msg);
                        }
                    }
                }
            }
            if let Some(chat) = self.state.write().await.direct_chats.get_mut(conv_id) {
                if live_sid.is_some() {
                    chat.runtime_session_id = live_sid;
                }
                if let Some(gv) = gen_val {
                    chat.execution_generation = gv;
                }
                if !resumed_msgs.is_empty() {
                    got_resume_msgs = true;
                    chat.messages = resumed_msgs;
                }
            }
        }

        if append_older || !got_resume_msgs {
            if let Ok(page) = http.post_history_page(&sid, 50, offset).await {
                let rows = page
                    .get("messages")
                    .or_else(|| page.get("items"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let has_more = page
                    .get("has_more")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                let mut parsed = Vec::with_capacity(rows.len());
                for (idx, row) in rows.iter().enumerate() {
                    if let Some(msg) =
                        parse_history_row(conv_id, (offset as i64) + (idx as i64) + 1, row)
                    {
                        parsed.push(msg);
                    }
                }

                let mut st = self.state.write().await;
                if let Some(chat) = st.direct_chats.get_mut(conv_id) {
                    if append_older {
                        for m in parsed {
                            if !chat.messages.iter().any(|ex| ex.id == m.id) {
                                chat.messages.push(m);
                            }
                        }
                        chat.messages.sort_by_key(|m| m.seq);
                    } else if !parsed.is_empty() {
                        chat.messages = parsed;
                    }
                    chat.has_more = has_more;
                }
            }
        }
        Ok(())
    }

    pub(crate) async fn create_direct_chat(
        &self,
        gateway_id: &str,
        profile: Option<&str>,
        title: Option<&str>,
        model: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> CoreResult<()> {
        let ws = self.clone_ws(gateway_id).await?;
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
        let conv_id = format!("dm:{gateway_id}:{stored_sid}");
        let chat_title = normalize_opt(title).unwrap_or_else(|| format!("{gateway_id} Chat"));
        {
            let mut st = self.state.write().await;
            st.direct_chats
                .entry(conv_id.clone())
                .or_insert_with(|| DirectChatRecord {
                    conversation_id: conv_id.clone(),
                    gateway_id: gateway_id.to_string(),
                    session_id: stored_sid,
                    runtime_session_id: Some(runtime_sid),
                    title: chat_title,
                    profile: normalize_opt(profile),
                    model: normalize_opt(model),
                    reasoning_effort: normalize_opt(reasoning_effort),
                    running: false,
                    updated_at: now_secs(),
                    last_preview: None,
                    messages: Vec::new(),
                    has_more: false,
                    execution_generation: 0,
                    streaming_thinking: String::new(),
                    streaming_text: String::new(),
                    tool_events: Vec::new(),
                });
            st.open_conversation_id = Some(conv_id.clone());
        }
        let _ = self.sync_one_gateway(gateway_id).await;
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
    ) -> CoreResult<()> {
        let clean = text.trim();
        if clean.is_empty() {
            return Err(CoreError::InvalidCommand(
                "message text must not be empty".to_string(),
            ));
        }

        if conversation_id.starts_with("room:") {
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
            let event_id = format!("u-{}", Uuid::new_v4());
            let tid = normalize_opt(thread_id).unwrap_or_else(|| format!("thr-{}", Uuid::new_v4()));

            match room.transport {
                RoomTransportKind::HostRpc => {
                    let ws = self.clone_ws(&room.primary_gateway_id).await?;
                    let _ = ws
                        .groups_send(&room.room_id, Some(&event_id), clean, &tid, None)
                        .await?;
                }
                RoomTransportKind::MemberCopy => {
                    let http = self.clone_http(&room.primary_gateway_id).await?;
                    let _ = http
                        .post_room_copy_message(&room.room_id, &event_id, clean)
                        .await?;
                }
                _ => {
                    let msg = room
                        .subject_mismatch_notice
                        .unwrap_or_else(|| "Group is still starting; cannot send yet".to_string());
                    return Err(CoreError::InvalidCommand(msg));
                }
            }
            self.set_conversation_draft(conversation_id, "").await?;
            let _ = self.sync_room_messages(conversation_id).await;
            return Ok(());
        }

        let requested_model = normalize_opt(model);
        let requested_effort = normalize_opt(reasoning_effort);
        let (gw_id, stored_sid, existing_runtime_sid, profile, effective_model, effective_effort) = {
            let st = self.state.read().await;
            let chat = st.direct_chats.get(conversation_id).ok_or_else(|| {
                CoreError::NotFound(format!("chat '{conversation_id}' not found"))
            })?;
            (
                chat.gateway_id.clone(),
                chat.session_id.clone(),
                chat.runtime_session_id.clone(),
                chat.profile.clone(),
                requested_model.clone().or_else(|| chat.model.clone()),
                requested_effort
                    .clone()
                    .or_else(|| chat.reasoning_effort.clone()),
            )
        };
        let ws = self.clone_ws(&gw_id).await?;
        let target_sid = if let Some(rt) = existing_runtime_sid {
            rt
        } else {
            let snap = ws.session_resume(&stored_sid, profile.as_deref()).await?;
            let live = snap
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&stored_sid)
                .to_string();
            let gen_val = snap.get("execution_generation").and_then(Value::as_i64);
            if let Some(chat) = self
                .state
                .write()
                .await
                .direct_chats
                .get_mut(conversation_id)
            {
                chat.runtime_session_id = Some(live.clone());
                if let Some(gv) = gen_val {
                    chat.execution_generation = gv;
                }
            }
            live
        };

        let sub_id = format!("sub-{}", Uuid::new_v4());
        {
            let mut st = self.state.write().await;
            if let Some(chat) = st.direct_chats.get_mut(conversation_id) {
                let ts = now_secs();
                let next_seq = (chat.messages.len() as i64) + 1;
                if let Some(m) = requested_model {
                    chat.model = Some(m);
                }
                if let Some(r) = requested_effort {
                    chat.reasoning_effort = Some(r);
                }
                chat.running = true;
                chat.last_preview = Some(clean.to_string());
                chat.updated_at = ts;
                chat.messages.push(UnifiedMessage {
                    id: format!("local:{sub_id}"),
                    conversation_id: conversation_id.to_string(),
                    seq: next_seq,
                    role: "user".to_string(),
                    sender_name: "You".to_string(),
                    sender_handle: None,
                    sender_gateway_label: None,
                    is_outgoing: true,
                    text: clean.to_string(),
                    reasoning: None,
                    tool_events: Vec::new(),
                    timestamp: ts,
                    thread_id: None,
                    delivery_status: Some("sent".to_string()),
                    event_kind: "message.user".to_string(),
                });
            }
        }
        self.set_conversation_draft(conversation_id, "").await?;
        self.emit_state().await;
        if let Err(err) = ws
            .prompt_submit(
                &target_sid,
                clean,
                Some(&sub_id),
                profile.as_deref(),
                effective_model.as_deref(),
                effective_effort.as_deref(),
            )
            .await
        {
            if let Some(chat) = self
                .state
                .write()
                .await
                .direct_chats
                .get_mut(conversation_id)
            {
                chat.running = false;
            }
            self.emit_state().await;
            return Err(CoreError::Hermes(err));
        }
        Ok(())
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

        let (gw_id, sid, gen_val) = {
            let st = self.state.read().await;
            let chat = st.direct_chats.get(conversation_id).ok_or_else(|| {
                CoreError::NotFound(format!("chat '{conversation_id}' not found"))
            })?;
            let sid = chat
                .runtime_session_id
                .clone()
                .unwrap_or_else(|| chat.session_id.clone());
            (chat.gateway_id.clone(), sid, chat.execution_generation)
        };
        let ws = self.clone_ws(&gw_id).await?;
        let _ = ws.session_interrupt(&sid, gen_val, None).await?;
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
            let entry = st
                .prefs
                .entry(conversation_id.to_string())
                .or_insert_with(|| ConversationPref {
                    conversation_id: conversation_id.to_string(),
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
        {
            let mut st = self.state.write().await;
            if text.is_empty() {
                st.drafts_text.remove(conversation_id);
            } else {
                st.drafts_text
                    .insert(conversation_id.to_string(), text.to_string());
            }
        }
        self.store
            .lock()
            .expect("store lock")
            .save_draft(conversation_id, text)?;
        Ok(())
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
