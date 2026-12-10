//! Conversation opening, history loading, and unified messaging for `HomiesEngine`.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;
use uuid::Uuid;

use crate::dto_views::{RoomTransportKind, UnifiedMessage};
use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};
use crate::store::ConversationPref;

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
        let (gw_id, sid, offset) = {
            let st = self.state.read().await;
            let chat = st.direct_chats.get(conv_id).ok_or_else(|| {
                CoreError::NotFound(format!("conversation '{conv_id}' not found"))
            })?;
            let off = if append_older {
                chat.messages.len() as u32
            } else {
                0
            };
            (chat.gateway_id.clone(), chat.session_id.clone(), off)
        };

        let http = self.clone_http(&gw_id).await?;
        let ws = self.clone_ws(&gw_id).await?;

        if let Ok(snap) = ws.session_resume(&sid, None).await {
            if let Some(gen_val) = snap.get("execution_generation").and_then(Value::as_i64) {
                if let Some(chat) = self.state.write().await.direct_chats.get_mut(conv_id) {
                    chat.execution_generation = gen_val;
                }
            }
        }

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
        Ok(())
    }

    pub(crate) async fn create_direct_chat(
        &self,
        gateway_id: &str,
        profile: Option<&str>,
        title: Option<&str>,
    ) -> CoreResult<()> {
        let ws = self.clone_ws(gateway_id).await?;
        let res = ws.session_create(title, profile).await?;
        let sid = res
            .get("session_id")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                CoreError::InvalidCommand("session.create returned no session_id".into())
            })?
            .to_string();
        let conv_id = format!("dm:{gateway_id}:{sid}");
        self.sync_one_gateway(gateway_id).await?;
        self.state.write().await.open_conversation_id = Some(conv_id);
        Ok(())
    }

    pub(crate) async fn send_message(
        &self,
        conversation_id: &str,
        text: &str,
        thread_id: Option<&str>,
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
            let tid = thread_id
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("thr-{}", Uuid::new_v4()));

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
                    return Err(CoreError::InvalidCommand(
                        "Group is still starting; cannot send yet".to_string(),
                    ));
                }
            }
            self.set_conversation_draft(conversation_id, "").await?;
            let _ = self.sync_room_messages(conversation_id).await;
            return Ok(());
        }

        let (gw_id, sid) = {
            let st = self.state.read().await;
            let chat = st.direct_chats.get(conversation_id).ok_or_else(|| {
                CoreError::NotFound(format!("chat '{conversation_id}' not found"))
            })?;
            (chat.gateway_id.clone(), chat.session_id.clone())
        };
        let ws = self.clone_ws(&gw_id).await?;
        let sub_id = format!("sub-{}", Uuid::new_v4());
        {
            let mut st = self.state.write().await;
            if let Some(chat) = st.direct_chats.get_mut(conversation_id) {
                let ts = now_secs();
                let next_seq = (chat.messages.len() as i64) + 1;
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
        let _ = ws.prompt_submit(&sid, clean, Some(&sub_id), None).await?;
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
            (
                chat.gateway_id.clone(),
                chat.session_id.clone(),
                chat.execution_generation,
            )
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

fn parse_history_row(conv_id: &str, seq: i64, row: &Value) -> Option<UnifiedMessage> {
    let role = row
        .get("role")
        .and_then(Value::as_str)
        .unwrap_or("assistant")
        .to_string();
    let text = row
        .get("text")
        .or_else(|| row.get("content"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if text.is_empty() {
        return None;
    }
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("hist:{conv_id}:{seq}"));
    let ts = row
        .get("timestamp")
        .or_else(|| row.get("created_at"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let is_outgoing = role == "user";
    Some(UnifiedMessage {
        id,
        conversation_id: conv_id.to_string(),
        seq,
        role: role.clone(),
        sender_name: if is_outgoing {
            "You".to_string()
        } else {
            "Hermes".to_string()
        },
        sender_handle: None,
        sender_gateway_label: None,
        is_outgoing,
        text,
        reasoning: row
            .get("reasoning")
            .and_then(Value::as_str)
            .map(str::to_string),
        tool_events: Vec::new(),
        timestamp: ts,
        thread_id: None,
        delivery_status: Some("delivered".to_string()),
        event_kind: format!("message.{role}"),
    })
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
