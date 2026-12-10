//! Live WebSocket event stream handler for `HomiesEngine`.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use homies_hermes::GatewayEvent;
use serde_json::json;

use crate::dto_views::{ToolEventView, UnifiedMessage};
use crate::engine::HomiesEngine;
use crate::state::{AppState, DirectChatRecord};

fn find_direct_chat_mut<'a>(
    st: &'a mut AppState,
    gateway_id: &str,
    sid: &str,
) -> Option<&'a mut DirectChatRecord> {
    let exact = format!("dm:{gateway_id}:{sid}");
    if st.direct_chats.contains_key(&exact) {
        return st.direct_chats.get_mut(&exact);
    }
    st.direct_chats
        .values_mut()
        .find(|c| c.gateway_id == gateway_id && c.runtime_session_id.as_deref() == Some(sid))
}

impl HomiesEngine {
    pub(crate) async fn handle_ws_event(self: &Arc<Self>, gateway_id: &str, event: GatewayEvent) {
        let mut changed = false;
        let mut trigger_refresh = false;
        {
            let mut st = self.state.write().await;
            match event {
                GatewayEvent::MessageStart {
                    session_id: Some(sid),
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        chat.running = true;
                        chat.streaming_thinking.clear();
                        chat.streaming_text.clear();
                        chat.tool_events.clear();
                        changed = true;
                    }
                }
                GatewayEvent::ThinkingDelta {
                    session_id: Some(sid),
                    text,
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        chat.running = true;
                        chat.streaming_thinking.push_str(&text);
                        changed = true;
                    }
                }
                GatewayEvent::MessageDelta {
                    session_id: Some(sid),
                    text,
                    segment_break,
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        chat.running = true;
                        if segment_break && !chat.streaming_text.is_empty() {
                            chat.streaming_text.push_str("\n\n");
                        } else {
                            chat.streaming_text.push_str(&text);
                        }
                        changed = true;
                    }
                }
                GatewayEvent::ToolCall {
                    session_id: Some(sid),
                    call_id,
                    name,
                    arguments,
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        chat.running = true;
                        if let Some(ex) = chat
                            .tool_events
                            .iter_mut()
                            .find(|t| !call_id.is_empty() && t.call_id == call_id)
                        {
                            ex.name = name;
                            ex.arguments = arguments;
                        } else {
                            chat.tool_events.push(ToolEventView {
                                call_id,
                                name,
                                arguments,
                                output: None,
                                is_error: false,
                                completed: false,
                            });
                        }
                        changed = true;
                    }
                }
                GatewayEvent::ToolResult {
                    session_id: Some(sid),
                    call_id,
                    name,
                    output,
                    is_error,
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        if let Some(ex) = chat
                            .tool_events
                            .iter_mut()
                            .find(|t| !call_id.is_empty() && t.call_id == call_id)
                        {
                            ex.output = Some(output);
                            ex.is_error = is_error;
                            ex.completed = true;
                        } else {
                            chat.tool_events.push(ToolEventView {
                                call_id,
                                name,
                                arguments: json!({}),
                                output: Some(output),
                                is_error,
                                completed: true,
                            });
                        }
                        changed = true;
                    }
                }
                GatewayEvent::MessageComplete {
                    session_id: Some(sid),
                    text,
                    reasoning,
                    ..
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        let conv_id = chat.conversation_id.clone();
                        chat.running = false;
                        let final_text = if text.is_empty() {
                            std::mem::take(&mut chat.streaming_text)
                        } else {
                            chat.streaming_text.clear();
                            text
                        };
                        let final_reasoning = reasoning.or_else(|| {
                            let t = std::mem::take(&mut chat.streaming_thinking);
                            if t.is_empty() {
                                None
                            } else {
                                Some(t)
                            }
                        });
                        let tools = std::mem::take(&mut chat.tool_events);
                        if !final_text.is_empty() || !tools.is_empty() {
                            let ts = now_secs();
                            let next_seq = (chat.messages.len() as i64) + 1;
                            chat.last_preview = Some(final_text.clone());
                            chat.updated_at = ts;
                            chat.messages.push(UnifiedMessage {
                                id: format!("dm-msg:{sid}:{next_seq}"),
                                conversation_id: conv_id,
                                seq: next_seq,
                                role: "assistant".to_string(),
                                sender_name: chat
                                    .profile
                                    .clone()
                                    .unwrap_or_else(|| "Hermes".to_string()),
                                sender_handle: None,
                                sender_gateway_label: None,
                                is_outgoing: false,
                                text: final_text,
                                reasoning: final_reasoning,
                                tool_events: tools,
                                timestamp: ts,
                                thread_id: None,
                                delivery_status: None,
                                event_kind: "message.assistant".to_string(),
                            });
                        }
                        changed = true;
                    }
                }
                GatewayEvent::SessionTitle {
                    session_id: Some(sid),
                    title,
                } => {
                    if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, &sid) {
                        chat.title = title;
                        changed = true;
                    }
                }
                GatewayEvent::SessionsChanged
                | GatewayEvent::ServerRequest(_)
                | GatewayEvent::RequestCancelled { .. } => {
                    trigger_refresh = true;
                }
                GatewayEvent::RawNotification { method, params } if method == "session.info" => {
                    let payload = params.get("payload").unwrap_or(&params);
                    let sid = params
                        .get("session_id")
                        .or_else(|| payload.get("session_id"))
                        .and_then(|v| v.as_str());
                    if let Some(sid) = sid {
                        if let Some(chat) = find_direct_chat_mut(&mut st, gateway_id, sid) {
                            if let Some(m) = payload
                                .get("model")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                            {
                                chat.model = Some(m.to_string());
                            }
                            if let Some(p) = payload
                                .get("provider")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.is_empty())
                            {
                                chat.provider = Some(p.to_string());
                            }
                            if let Some(r) =
                                payload.get("reasoning_effort").and_then(|v| v.as_str())
                            {
                                chat.reasoning_effort = if r.is_empty() {
                                    None
                                } else {
                                    Some(r.to_string())
                                };
                            }
                            changed = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if changed {
            self.emit_state().await;
        }
        if trigger_refresh {
            let _ = self.sync_one_gateway(gateway_id).await;
        }
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
