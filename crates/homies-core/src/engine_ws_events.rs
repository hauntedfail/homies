//! Live WebSocket event stream handler for `HomiesEngine`.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use homies_hermes::GatewayEvent;
use serde_json::json;

use crate::dto_views::ToolEventView;
use crate::engine::HomiesEngine;
use crate::instance_identity::{accepts_stream_from, find_direct_chat_mut};
use crate::state::{AppState, DirectChatRecord};
use crate::turn_complete::{apply_turn_complete, TurnOutcome};

/// The chat a streaming event belongs to, if this gateway is the alias the chat listens on.
fn stream_chat_mut<'a>(
    st: &'a mut AppState,
    gateway_id: &str,
    sid: &str,
) -> Option<&'a mut DirectChatRecord> {
    let accepted = {
        let chat = find_direct_chat_mut(st, gateway_id, sid)?;
        let conversation_id = chat.conversation_id.clone();
        let chat = st.direct_chats.get(&conversation_id)?;
        accepts_stream_from(&st.gateways, chat, gateway_id).then_some(conversation_id)
    }?;
    st.direct_chats.get_mut(&accepted)
}

impl HomiesEngine {
    pub(crate) async fn handle_ws_event(self: &Arc<Self>, gateway_id: &str, event: GatewayEvent) {
        let mut changed = false;
        let mut trigger_refresh = false;
        let mut refresh_open = false;
        {
            let mut st = self.state.write().await;
            match event {
                GatewayEvent::MessageStart {
                    session_id: Some(sid),
                    ..
                } => {
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
                        chat.running = true;
                        chat.streaming_thinking.clear();
                        chat.streaming_text.clear();
                        chat.tool_events.clear();
                        changed = true;
                        // A turn began, possibly from another client: fetch its prompt row.
                        refresh_open = true;
                    }
                }
                GatewayEvent::ThinkingDelta {
                    session_id: Some(sid),
                    text,
                    ..
                } => {
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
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
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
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
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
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
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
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
                    receipt,
                    ..
                } => {
                    if let Some(chat) = stream_chat_mut(&mut st, gateway_id, &sid) {
                        apply_turn_complete(
                            chat,
                            TurnOutcome {
                                text,
                                reasoning,
                                receipt: &receipt,
                                now: now_secs(),
                            },
                        );
                        changed = true;
                        refresh_open = true;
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
            self.emit_state().await;
            refresh_open = true;
        }
        if refresh_open {
            // Off the event loop: a slow history fetch must not stall this gateway's stream.
            let engine = Arc::clone(self);
            tokio::spawn(async move {
                let _ = engine.refresh_open_direct_if_needed().await;
            });
        }
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
