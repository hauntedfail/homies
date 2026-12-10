//! Live WebSocket event stream handler for `HomiesEngine`.

use std::sync::Arc;

use homies_hermes::GatewayEvent;
use serde_json::json;

use crate::dto_views::ToolEventView;
use crate::engine::HomiesEngine;
use crate::instance_identity::{accepts_stream_from, find_direct_chat_mut, same_backend};
use crate::state::{AppState, DirectChatRecord};
use crate::turn_complete::{
    admit_live_event, append_interim, apply_turn_complete, begin_turn, failure_reason,
    is_failed_status, is_terminal_status, push_segment_break, seal_open_turn, unix_now,
    TurnOutcome,
};

/// Follow-up work an applied event asks of the engine.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EventEffects {
    /// The snapshot changed and must be emitted again.
    pub changed: bool,
    /// The gateway's sessions must be synced: the authority on which chats still run.
    pub sync_gateway: bool,
    /// The open direct chat's history must be refreshed.
    pub refresh_open: bool,
}

/// Whether `chat` takes live events from `gateway_id`: its own backend, through the alias it
/// listens on.
fn listens_on(st: &AppState, chat: &DirectChatRecord, gateway_id: &str) -> bool {
    same_backend(&st.gateways, &chat.gateway_id, gateway_id)
        && accepts_stream_from(&st.gateways, chat, gateway_id)
}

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

/// The chat a `run.status` belongs to. The event names only its run: the chat following that
/// run, else the only running chat on this gateway that follows no run. `None` for a run a
/// chat already sealed, so a repeated status never ends a later turn.
fn run_chat_mut<'a>(
    st: &'a mut AppState,
    gateway_id: &str,
    run_id: &str,
) -> Option<&'a mut DirectChatRecord> {
    let named = Some(run_id).filter(|run| !run.is_empty());
    let mut followers = Vec::new();
    let mut unnamed = Vec::new();
    for chat in st.direct_chats.values() {
        if !listens_on(st, chat, gateway_id) {
            continue;
        }
        if named.is_some() && chat.last_completed_run.as_deref() == named {
            return None;
        }
        if named.is_some() && chat.run_id.as_deref() == named {
            followers.push(chat.conversation_id.clone());
        } else if chat.running && chat.run_id.is_none() {
            unnamed.push(chat.conversation_id.clone());
        }
    }
    let target = match (followers.pop(), unnamed.as_slice()) {
        (Some(follower), _) => follower,
        (None, [only]) => only.clone(),
        _ => return None,
    };
    st.direct_chats.get_mut(&target)
}

/// Apply one gateway event to the state and report what the engine must do next.
pub(crate) fn apply_gateway_event(
    st: &mut AppState,
    gateway_id: &str,
    event: GatewayEvent,
    now: i64,
) -> EventEffects {
    let mut fx = EventEffects::default();
    match event {
        GatewayEvent::MessageStart {
            session_id: Some(sid),
            run_id,
            ..
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                if begin_turn(chat, run_id.as_deref(), now) {
                    fx.changed = true;
                    // A turn began, possibly from another client: fetch its prompt row.
                    fx.refresh_open = true;
                }
            }
        }
        GatewayEvent::ThinkingDelta {
            run_id,
            session_id: Some(sid),
            text,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                if admit_live_event(chat, run_id.as_deref()) {
                    chat.streaming_thinking.push_str(&text);
                    fx.changed = true;
                }
            }
        }
        GatewayEvent::MessageDelta {
            run_id,
            session_id: Some(sid),
            text,
            segment_break,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                if admit_live_event(chat, run_id.as_deref()) {
                    if segment_break {
                        push_segment_break(&mut chat.streaming_text);
                    } else {
                        chat.streaming_text.push_str(&text);
                    }
                    fx.changed = true;
                }
            }
        }
        GatewayEvent::MessageInterim {
            session_id: Some(sid),
            text,
            already_streamed,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                fx.changed =
                    admit_live_event(chat, None) && append_interim(chat, &text, already_streamed);
            }
        }
        GatewayEvent::ToolCall {
            run_id,
            session_id: Some(sid),
            call_id,
            name,
            arguments,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                if admit_live_event(chat, run_id.as_deref()) {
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
                    fx.changed = true;
                }
            }
        }
        GatewayEvent::ToolResult {
            run_id,
            session_id: Some(sid),
            call_id,
            name,
            output,
            is_error,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                if admit_live_event(chat, run_id.as_deref()) {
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
                    fx.changed = true;
                }
            }
        }
        GatewayEvent::MessageComplete {
            session_id: Some(sid),
            text,
            reasoning,
            status,
            error,
            receipt,
        } => {
            if let Some(chat) = stream_chat_mut(st, gateway_id, &sid) {
                // Every status ends the turn; a failure also says why when it left no text.
                let failed = error.is_some() || is_failed_status(&status);
                apply_turn_complete(
                    chat,
                    TurnOutcome {
                        text,
                        reasoning,
                        receipt: &receipt,
                        now,
                        error: failed.then(|| failure_reason(error)),
                    },
                );
                fx.changed = true;
                fx.refresh_open = true;
            }
        }
        GatewayEvent::RunStatus {
            run_id,
            status,
            detail,
        } if is_terminal_status(&status) => {
            if let Some(chat) = run_chat_mut(st, gateway_id, &run_id) {
                if chat.run_id.is_none() && !run_id.is_empty() {
                    // Remember the run, so its late events and repeated status are ignored.
                    chat.run_id = Some(run_id);
                }
                let error = is_failed_status(&status).then(|| failure_reason(detail));
                if seal_open_turn(chat, error, now) {
                    fx.changed = true;
                    fx.refresh_open = true;
                }
            }
        }
        GatewayEvent::Ready(_) | GatewayEvent::ReplayGap { .. } => {
            // Events of this connection may be missing, so no turn seen through it can be
            // trusted as still open. The session sync restores `running` where it still is.
            let listening: Vec<String> = st
                .direct_chats
                .values()
                .filter(|chat| listens_on(st, chat, gateway_id))
                .map(|chat| chat.conversation_id.clone())
                .collect();
            for conversation_id in listening {
                if let Some(chat) = st.direct_chats.get_mut(&conversation_id) {
                    fx.changed |= seal_open_turn(chat, None, now);
                }
            }
            fx.sync_gateway = true;
        }
        GatewayEvent::SessionTitle {
            session_id: Some(sid),
            title,
        } => {
            if let Some(chat) = find_direct_chat_mut(st, gateway_id, &sid) {
                chat.title = title;
                fx.changed = true;
            }
        }
        GatewayEvent::SessionsChanged
        | GatewayEvent::ServerRequest(_)
        | GatewayEvent::RequestCancelled { .. } => {
            fx.sync_gateway = true;
        }
        GatewayEvent::RawNotification { method, params } if method == "session.info" => {
            let payload = params.get("payload").unwrap_or(&params);
            let sid = params
                .get("session_id")
                .or_else(|| payload.get("session_id"))
                .and_then(|v| v.as_str());
            if let Some(sid) = sid {
                if let Some(chat) = find_direct_chat_mut(st, gateway_id, sid) {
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
                    if let Some(r) = payload.get("reasoning_effort").and_then(|v| v.as_str()) {
                        chat.reasoning_effort = if r.is_empty() {
                            None
                        } else {
                            Some(r.to_string())
                        };
                    }
                    fx.changed = true;
                }
            }
        }
        _ => {}
    }
    fx
}

impl HomiesEngine {
    pub(crate) async fn handle_ws_event(self: &Arc<Self>, gateway_id: &str, event: GatewayEvent) {
        let fx = {
            let mut st = self.state.write().await;
            apply_gateway_event(&mut st, gateway_id, event, unix_now())
        };
        if fx.changed {
            self.emit_state().await;
        }
        if fx.sync_gateway {
            let _ = self.sync_one_gateway(gateway_id).await;
            self.emit_state().await;
        }
        if fx.refresh_open || fx.sync_gateway {
            // Off the event loop: a slow history fetch must not stall this gateway's stream.
            let engine = Arc::clone(self);
            tokio::spawn(async move {
                let _ = engine.refresh_open_direct_if_needed().await;
            });
        }
    }
}

#[cfg(test)]
#[path = "engine_ws_events_test.rs"]
mod tests;
