//! Authoritative direct-chat turn state reconciliation across WS replay and `prompt.receipt`.

use homies_hermes::{
    notification_to_event, GatewayEvent, PromptOutcome, PromptReceipt, RpcNotification, TurnReceipt,
};
use serde_json::Value;

use crate::engine_turn_reconcile::{upsert_tool_call, upsert_tool_result};
use crate::history_parse::row_message_id;
use crate::message_merge::mark_submission_sent;
use crate::state::DirectChatRecord;
use crate::turn_complete::{
    admit_live_event, append_interim, apply_turn_complete, begin_turn, failure_reason,
    is_failed_status, is_interrupted_status, is_terminal_status, push_segment_break,
    seal_open_turn, TurnOutcome,
};

/// Authoritative turn state produced by reconciling replayed events and `prompt.receipt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoritativeTurnState {
    /// No turn is open on this chat.
    Idle,
    /// Turn is queued behind an active turn on the gateway.
    Queued {
        /// Gateway admission id for the queued prompt.
        admission_id: String,
    },
    /// Turn is actively running or awaiting interactive input.
    Running {
        /// Gateway admission id when known.
        admission_id: Option<String>,
    },
    /// Turn completed normally.
    Completed {
        /// Durable assistant transcript row id when known.
        assistant_row_id: Option<i64>,
    },
    /// Turn was interrupted or cancelled before completing.
    Interrupted,
    /// Turn terminated with a failure.
    Failed {
        /// Human-readable reason reported by the gateway.
        reason: String,
        /// Whether the gateway considers the failure safe to retry.
        retryable: Option<bool>,
        /// Whether tools or other side effects ran prior to failure.
        partial_side_effects: bool,
    },
}

impl AuthoritativeTurnState {
    /// True while the turn is non-terminal (`Queued` or `Running`).
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Queued { .. } | Self::Running { .. })
    }

    /// True once the turn reached a terminal state (`Completed`, `Interrupted`, or `Failed`).
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Completed { .. } | Self::Interrupted | Self::Failed { .. }
        )
    }
}

/// Outcome of reconciling a [`DirectChatRecord`] against replay events and an optional receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnReconcileResult {
    /// Authoritative turn state after reconciliation.
    pub state: AuthoritativeTurnState,
    /// True when the chat state mutated.
    pub changed: bool,
    /// True when the open chat should refresh its durable transcript slice.
    pub needs_history_refresh: bool,
}

/// Parse a `session.events.since` RPC response payload into sequenced [`GatewayEvent`] pairs.
pub fn parse_replay_events(value: &Value) -> Vec<(Option<i64>, GatewayEvent)> {
    let items = value
        .get("events")
        .or_else(|| value.get("items"))
        .and_then(Value::as_array)
        .or_else(|| value.as_array());
    let Some(items) = items else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let seq = item
            .get("seq")
            .or_else(|| item.get("sequence"))
            .or_else(|| item.get("params").and_then(|p| p.get("seq")))
            .and_then(Value::as_i64);
        let notif = if let Some(method) = item.get("method").and_then(Value::as_str) {
            RpcNotification::new(method, item.get("params").cloned())
        } else if item.get("type").and_then(Value::as_str).is_some() {
            RpcNotification::new("event", Some(item.clone()))
        } else {
            continue;
        };
        if let Ok(event) = notification_to_event(notif) {
            out.push((seq, event));
        }
    }
    out
}

/// Reconcile a [`DirectChatRecord`] against replayed stream events and an optional `prompt.receipt`.
///
/// Never clears `chat.running` while an `admission_id` remains non-terminal.
pub fn reconcile_direct_turn(
    chat: &mut DirectChatRecord,
    replayed_events: &[(Option<i64>, GatewayEvent)],
    receipt: Option<&PromptReceipt>,
    now: i64,
) -> TurnReconcileResult {
    let mut changed = false;
    let mut needs_history_refresh = false;
    let mut terminal_from_events: Option<AuthoritativeTurnState> = None;

    for (seq, event) in replayed_events {
        if let Some(s) = *seq {
            if chat.last_event_seq > 0 && s <= chat.last_event_seq {
                continue;
            }
            chat.last_event_seq = chat.last_event_seq.max(s);
        }
        apply_replayed_event(
            chat,
            event,
            now,
            &mut changed,
            &mut needs_history_refresh,
            &mut terminal_from_events,
        );
    }

    let state = match receipt {
        Some(r) => apply_prompt_receipt(
            chat,
            r,
            terminal_from_events.is_some(),
            now,
            &mut changed,
            &mut needs_history_refresh,
        ),
        None => match terminal_from_events {
            Some(terminal) => terminal,
            None if chat.active_admission_id.is_some() => AuthoritativeTurnState::Running {
                admission_id: chat.active_admission_id.clone(),
            },
            None if chat.running => AuthoritativeTurnState::Running { admission_id: None },
            None => AuthoritativeTurnState::Idle,
        },
    };

    TurnReconcileResult {
        state,
        changed,
        needs_history_refresh,
    }
}

fn apply_replayed_event(
    chat: &mut DirectChatRecord,
    event: &GatewayEvent,
    now: i64,
    changed: &mut bool,
    needs_history_refresh: &mut bool,
    terminal_from_events: &mut Option<AuthoritativeTurnState>,
) {
    match event {
        GatewayEvent::MessageStart { run_id, .. } => {
            *changed |= begin_turn(chat, run_id.as_deref(), now);
        }
        GatewayEvent::ThinkingDelta { run_id, text, .. } => {
            if admit_live_event(chat, run_id.as_deref()) {
                chat.streaming_thinking.push_str(text);
                *changed = true;
            }
        }
        GatewayEvent::MessageDelta {
            run_id,
            text,
            segment_break,
            ..
        } => {
            if admit_live_event(chat, run_id.as_deref()) {
                if *segment_break {
                    push_segment_break(&mut chat.streaming_text);
                } else {
                    chat.streaming_text.push_str(text);
                }
                *changed = true;
            }
        }
        GatewayEvent::MessageInterim {
            text,
            already_streamed,
            ..
        } => {
            *changed |=
                admit_live_event(chat, None) && append_interim(chat, text, *already_streamed);
        }
        GatewayEvent::ToolCall {
            run_id,
            call_id,
            name,
            arguments,
            ..
        } => {
            if admit_live_event(chat, run_id.as_deref()) {
                upsert_tool_call(&mut chat.tool_events, call_id, name, arguments.clone());
                *changed = true;
            }
        }
        GatewayEvent::ToolResult {
            run_id,
            call_id,
            name,
            output,
            is_error,
            ..
        } => {
            if admit_live_event(chat, run_id.as_deref()) {
                upsert_tool_result(
                    &mut chat.tool_events,
                    call_id,
                    name,
                    output.clone(),
                    *is_error,
                );
                *changed = true;
            }
        }
        GatewayEvent::SessionTitle { title, .. } if !title.is_empty() && chat.title != *title => {
            chat.title = title.clone();
            *changed = true;
        }
        GatewayEvent::MessageComplete {
            text,
            reasoning,
            status,
            error,
            receipt: r,
            ..
        } => {
            let (state, reason) =
                terminal_state_from_status(status, error.clone(), r.assistant_row_id);
            apply_turn_complete(
                chat,
                TurnOutcome {
                    text: text.clone(),
                    reasoning: reasoning.clone(),
                    receipt: r,
                    now,
                    error: reason,
                },
            );
            *terminal_from_events = Some(state);
            *changed = true;
            *needs_history_refresh = true;
        }
        GatewayEvent::RunStatus {
            run_id,
            status,
            detail,
        } if is_terminal_status(status)
            && !run_id.is_empty()
            && chat.run_id.as_deref() == Some(run_id.as_str()) =>
        {
            let (state, reason) = terminal_state_from_status(status, detail.clone(), None);
            if seal_open_turn(chat, reason, now) {
                *changed = true;
                *needs_history_refresh = true;
            }
            *terminal_from_events = Some(state);
        }
        _ => {}
    }
}

fn terminal_state_from_status(
    status: &str,
    detail: Option<String>,
    assistant_row_id: Option<i64>,
) -> (AuthoritativeTurnState, Option<String>) {
    let failed = detail.is_some() || is_failed_status(status);
    if failed {
        let reason = failure_reason(detail);
        return (
            AuthoritativeTurnState::Failed {
                reason: reason.clone(),
                retryable: None,
                partial_side_effects: false,
            },
            Some(reason),
        );
    }
    if is_interrupted_status(status) {
        return (AuthoritativeTurnState::Interrupted, None);
    }
    (AuthoritativeTurnState::Completed { assistant_row_id }, None)
}

fn apply_prompt_receipt(
    chat: &mut DirectChatRecord,
    r: &PromptReceipt,
    had_terminal_event: bool,
    now: i64,
    changed: &mut bool,
    needs_history_refresh: &mut bool,
) -> AuthoritativeTurnState {
    if let Some(gen_val) = r.execution_generation {
        if gen_val > chat.execution_generation {
            chat.execution_generation = gen_val;
            *changed = true;
        }
    }
    if let (Some(row), Some(sub)) = (r.user_row_id, r.submission_id.as_deref()) {
        mark_submission_sent(
            &mut chat.messages,
            sub,
            r.admission_id.as_deref(),
            Some((row_message_id(row), row)),
        );
        *changed = true;
    }

    match &r.outcome {
        PromptOutcome::Queued => {
            let adm = r
                .admission_id
                .clone()
                .or_else(|| chat.active_admission_id.clone())
                .unwrap_or_default();
            if !adm.is_empty() && chat.active_admission_id.as_deref() != Some(adm.as_str()) {
                chat.active_admission_id = Some(adm.clone());
                *changed = true;
            }
            AuthoritativeTurnState::Queued { admission_id: adm }
        }
        PromptOutcome::Running => {
            let adm = r
                .admission_id
                .clone()
                .or_else(|| chat.active_admission_id.clone());
            if adm.is_some() && chat.active_admission_id != adm {
                chat.active_admission_id = adm.clone();
                *changed = true;
            }
            if !chat.running {
                chat.running = true;
                *changed = true;
            }
            AuthoritativeTurnState::Running { admission_id: adm }
        }
        PromptOutcome::Completed | PromptOutcome::Interrupted => {
            seal_terminal_receipt(chat, r, None, now, changed, needs_history_refresh);
            if matches!(r.outcome, PromptOutcome::Interrupted) {
                AuthoritativeTurnState::Interrupted
            } else {
                AuthoritativeTurnState::Completed {
                    assistant_row_id: r.assistant_row_id,
                }
            }
        }
        PromptOutcome::Failed => {
            let partial = r.partial_side_effects
                || !chat.tool_events.is_empty()
                || r.admission_id.as_deref().is_some_and(|adm| {
                    chat.messages.iter().any(|m| {
                        m.admission_id.as_deref() == Some(adm) && !m.tool_events.is_empty()
                    })
                });
            let reason = failure_reason(r.failure_reason.clone());
            if !had_terminal_event || chat_has_open_stream(chat) {
                seal_terminal_receipt(
                    chat,
                    r,
                    Some(reason.clone()),
                    now,
                    changed,
                    needs_history_refresh,
                );
            } else if chat.active_admission_id.take().is_some() {
                *changed = true;
            }
            *needs_history_refresh = true;
            AuthoritativeTurnState::Failed {
                reason,
                retryable: r.failure_retryable,
                partial_side_effects: partial,
            }
        }
        PromptOutcome::Other(_) => {
            if chat.running || chat.active_admission_id.is_some() {
                AuthoritativeTurnState::Running {
                    admission_id: chat.active_admission_id.clone(),
                }
            } else {
                AuthoritativeTurnState::Idle
            }
        }
    }
}

fn seal_terminal_receipt(
    chat: &mut DirectChatRecord,
    r: &PromptReceipt,
    error: Option<String>,
    now: i64,
    changed: &mut bool,
    needs_history_refresh: &mut bool,
) {
    let turn_receipt = TurnReceipt {
        admission_id: r.admission_id.clone(),
        submission_id: r.submission_id.clone(),
        user_row_id: r.user_row_id,
        assistant_row_id: r.assistant_row_id,
        ..Default::default()
    };
    if chat_has_open_stream(chat) || error.is_some() {
        apply_turn_complete(
            chat,
            TurnOutcome {
                text: String::new(),
                reasoning: None,
                receipt: &turn_receipt,
                now,
                error,
            },
        );
        *changed = true;
    } else if chat.active_admission_id.take().is_some() {
        *changed = true;
    }
    *needs_history_refresh = true;
}

fn chat_has_open_stream(chat: &DirectChatRecord) -> bool {
    chat.running
        || !chat.streaming_text.is_empty()
        || !chat.streaming_thinking.is_empty()
        || !chat.tool_events.is_empty()
}

#[cfg(test)]
#[path = "turn_reconcile_test.rs"]
mod tests;
