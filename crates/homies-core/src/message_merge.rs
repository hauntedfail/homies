//! Idempotent message ingestion: one upsert path for history rows, optimistic sends, and
//! live turn completions, with a single total order.
//!
//! Server rows are ordered by their server key (`seq`). Provisional rows (an optimistic send or
//! a live reply the server has not identified yet) always sort after every server row, in the
//! order they were created, until a server row reconciles them.

use std::collections::HashSet;

use crate::dto_views::{AttachmentView, UnifiedMessage};
use crate::history_parse::CONTENT_ID_PREFIX;

pub(crate) const STATUS_PENDING: &str = "pending";
pub(crate) const STATUS_SENT: &str = "sent";
pub(crate) const STATUS_FAILED: &str = "failed";

/// Id prefix of an optimistic outgoing message (`client:{submission_id}`).
pub(crate) const OPTIMISTIC_ID_PREFIX: &str = "client:";
/// Id prefix of a live assistant message the server has not identified by row id.
pub(crate) const LIVE_ID_PREFIX: &str = "dm-msg:";

/// Sender label history rows carry when the profile name is not known.
pub(crate) const GENERIC_SENDER: &str = "Hermes";

/// A provisional row may only pair with a same-text server row this close in time.
const RECONCILE_WINDOW_SECS: i64 = 600;

/// True for rows created locally that a server transcript row has not replaced yet.
pub(crate) fn is_provisional(msg: &UnifiedMessage) -> bool {
    msg.id.starts_with(OPTIMISTIC_ID_PREFIX) || msg.id.starts_with(LIVE_ID_PREFIX)
}

/// Next provisional ordering key: one past the largest key already present.
pub(crate) fn next_seq(messages: &[UnifiedMessage]) -> i64 {
    messages.iter().map(|m| m.seq).max().unwrap_or(0) + 1
}

/// Stable sort by `(provisional, seq, timestamp, id)`. Rows without any server identity keep
/// their arrival order among equals instead of being ordered by a content hash.
pub(crate) fn sort_messages(messages: &mut [UnifiedMessage]) {
    messages.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
}

fn sort_key(msg: &UnifiedMessage) -> (bool, i64, i64, &str) {
    let tie_break = if msg.id.starts_with(CONTENT_ID_PREFIX) {
        ""
    } else {
        msg.id.as_str()
    };
    (is_provisional(msg), msg.seq, msg.timestamp, tie_break)
}

/// Build the optimistic row for a submission that has not been acknowledged yet.
pub(crate) fn build_optimistic_message(
    conversation_id: &str,
    text: &str,
    submission_id: &str,
    seq: i64,
    timestamp: i64,
    attachments: Vec<AttachmentView>,
) -> UnifiedMessage {
    UnifiedMessage {
        id: format!("{OPTIMISTIC_ID_PREFIX}{submission_id}"),
        conversation_id: conversation_id.to_string(),
        seq,
        role: "user".to_string(),
        sender_name: "You".to_string(),
        is_outgoing: true,
        text: text.to_string(),
        timestamp,
        delivery_status: Some(STATUS_PENDING.to_string()),
        event_kind: "message.user".to_string(),
        submission_id: Some(submission_id.to_string()),
        attachments,
        ..UnifiedMessage::default()
    }
}

/// Insert or replace one message: matched by `id`, then by `submission_id` / `client_id` among
/// rows of the same role. Never leaves two rows for one message; keeps the list sorted.
pub(crate) fn upsert_message(messages: &mut Vec<UnifiedMessage>, incoming: UnifiedMessage) {
    upsert_unsorted(messages, incoming);
    sort_messages(messages);
}

fn upsert_unsorted(messages: &mut Vec<UnifiedMessage>, incoming: UnifiedMessage) {
    let by_id = messages.iter().position(|m| m.id == incoming.id);
    let by_key = messages
        .iter()
        .position(|m| m.id != incoming.id && shares_idempotency_key(m, &incoming));
    match (by_id, by_key) {
        (Some(at), duplicate) => {
            absorb(&mut messages[at], incoming);
            if let Some(dup) = duplicate {
                let stale = messages.remove(dup);
                let at = if dup < at { at - 1 } else { at };
                inherit(&mut messages[at], stale);
            }
        }
        (None, Some(at)) => absorb(&mut messages[at], incoming),
        (None, None) => messages.push(incoming),
    }
}

fn shares_idempotency_key(a: &UnifiedMessage, b: &UnifiedMessage) -> bool {
    if a.role != b.role {
        return false;
    }
    let keys = |m: &UnifiedMessage| [m.submission_id.clone(), m.client_id.clone()];
    let theirs: Vec<String> = keys(b).into_iter().flatten().collect();
    keys(a)
        .into_iter()
        .flatten()
        .any(|key| theirs.contains(&key))
}

/// Replace `target` with `incoming`, keeping local detail the incoming row does not carry.
fn absorb(target: &mut UnifiedMessage, incoming: UnifiedMessage) {
    let previous = std::mem::replace(target, incoming);
    inherit(target, previous);
}

fn inherit(target: &mut UnifiedMessage, older: UnifiedMessage) {
    if target.reasoning.is_none() {
        target.reasoning = older.reasoning;
    }
    if target.tool_events.is_empty() {
        target.tool_events = older.tool_events;
    }
    if target.attachments.is_empty() {
        target.attachments = older.attachments;
    }
    if target.timestamp == 0 {
        target.timestamp = older.timestamp;
    }
    if target.sender_name == GENERIC_SENDER && !older.sender_name.is_empty() {
        target.sender_name = older.sender_name;
    }
    target.submission_id = target.submission_id.take().or(older.submission_id);
    target.client_id = target.client_id.take().or(older.client_id);
    target.admission_id = target.admission_id.take().or(older.admission_id);
    target.thread_id = target.thread_id.take().or(older.thread_id);
    target.delivery_status = target.delivery_status.take().or(older.delivery_status);
}

/// Record a gateway acknowledgement on the optimistic row of `submission_id`. When the gateway
/// already names the durable transcript row, the message takes that identity and position.
pub(crate) fn mark_submission_sent(
    messages: &mut Vec<UnifiedMessage>,
    submission_id: &str,
    admission_id: Option<&str>,
    user_row: Option<(String, i64)>,
) {
    let Some(at) = position_of_submission(messages, submission_id) else {
        return;
    };
    let mut msg = messages.remove(at);
    if let Some(admission) = admission_id {
        msg.admission_id = Some(admission.to_string());
    }
    if matches!(
        msg.delivery_status.as_deref(),
        None | Some(STATUS_PENDING) | Some(STATUS_FAILED)
    ) {
        msg.delivery_status = Some(STATUS_SENT.to_string());
    }
    if let Some((id, seq)) = user_row {
        msg.id = id;
        msg.seq = seq;
    }
    upsert_message(messages, msg);
}

/// Keep a failed submission visible, marked `failed`, unless the server already confirmed it.
pub(crate) fn mark_submission_failed(messages: &mut [UnifiedMessage], submission_id: &str) {
    if let Some(at) = position_of_submission(messages, submission_id) {
        if messages[at].delivery_status.as_deref() == Some(STATUS_PENDING) {
            messages[at].delivery_status = Some(STATUS_FAILED.to_string());
        }
    }
}

/// Reset a failed provisional user row back to `pending` when retrying the same `submission_id`.
pub(crate) fn mark_submission_pending(
    messages: &mut [UnifiedMessage],
    submission_id: &str,
) -> bool {
    if let Some(at) = position_of_submission(messages, submission_id) {
        if messages[at].delivery_status.as_deref() == Some(STATUS_FAILED) {
            messages[at].delivery_status = Some(STATUS_PENDING.to_string());
            return true;
        }
    }
    false
}

fn position_of_submission(messages: &[UnifiedMessage], submission_id: &str) -> Option<usize> {
    messages
        .iter()
        .position(|m| m.is_outgoing && m.submission_id.as_deref() == Some(submission_id))
}

/// Merge a batch of parsed server rows (in server order) into `messages`.
///
/// Known rows are updated in place. A new server row replaces the provisional row it confirms
/// (same idempotency key, or same role and text close in time) instead of duplicating it.
/// With `hold_open_turn`, assistant and tool rows after the newest user row are left to the
/// live stream that is still rendering them.
pub(crate) fn merge_history(
    messages: &mut Vec<UnifiedMessage>,
    rows: Vec<UnifiedMessage>,
    hold_open_turn: bool,
) {
    let known: HashSet<String> = messages.iter().map(|m| m.id.clone()).collect();
    let batch: Vec<(String, bool, bool)> = rows
        .iter()
        .map(|r| (r.id.clone(), r.role == "user", r.role == "assistant"))
        .collect();
    let last_user = batch.iter().rposition(|(_, is_user, _)| *is_user);

    for (idx, row) in rows.into_iter().enumerate() {
        let is_known =
            known.contains(&row.id) || messages.iter().any(|m| shares_idempotency_key(m, &row));
        if is_known {
            upsert_unsorted(messages, row);
            continue;
        }
        let in_open_turn = last_user.is_none_or(|user_idx| idx > user_idx);
        if hold_open_turn && row.role != "user" && in_open_turn {
            continue;
        }
        match provisional_twin(messages, &row) {
            Some(at) => absorb(&mut messages[at], row),
            None => messages.push(row),
        }
    }
    sort_messages(messages);
    if !hold_open_turn {
        supersede_live_replies(messages, &batch, &known);
    }
}

/// Oldest provisional row that a new server row with the same role and text confirms.
fn provisional_twin(messages: &[UnifiedMessage], row: &UnifiedMessage) -> Option<usize> {
    let text = row.text.trim();
    if text.is_empty() {
        return None;
    }
    messages.iter().position(|m| {
        is_provisional(m)
            && m.role == row.role
            && m.text.trim() == text
            && (m.timestamp == 0
                || row.timestamp == 0
                || (m.timestamp - row.timestamp).abs() <= RECONCILE_WINDOW_SECS)
    })
}

/// Drop live assistant rows whose turn the server transcript now covers under different ids,
/// moving their reasoning and tool detail onto the turn's final server row.
fn supersede_live_replies(
    messages: &mut Vec<UnifiedMessage>,
    batch: &[(String, bool, bool)],
    known: &HashSet<String>,
) {
    // Each turn in the batch: the user row that opened it and its last assistant row.
    let mut turns: Vec<(Option<&str>, Option<&str>)> = vec![(None, None)];
    for (id, is_user, is_assistant) in batch {
        if *is_user {
            turns.push((Some(id.as_str()), None));
        } else if *is_assistant {
            if let Some(turn) = turns.last_mut() {
                turn.1 = Some(id.as_str());
            }
        }
    }

    let live_ids: Vec<String> = messages
        .iter()
        .filter(|m| m.id.starts_with(LIVE_ID_PREFIX) && m.role == "assistant")
        .map(|m| m.id.clone())
        .collect();
    let mut used: HashSet<&str> = HashSet::new();
    for live_id in live_ids.iter().rev() {
        let Some(at) = messages.iter().position(|m| &m.id == live_id) else {
            continue;
        };
        let opener = messages[..at]
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.id.as_str());
        let anchored = opener.and_then(|user| turns.iter().find(|turn| turn.0 == Some(user)));
        let final_row = match anchored {
            Some(turn) => turn.1.filter(|id| !used.contains(id)),
            None => turns
                .iter()
                .rev()
                .filter_map(|turn| turn.1)
                .find(|id| !known.contains(*id) && !used.contains(id)),
        };
        let Some(final_id) = final_row else {
            continue;
        };
        if !messages.iter().any(|m| m.id == final_id) {
            continue;
        }
        used.insert(final_id);
        let live = messages.remove(at);
        if let Some(target) = messages.iter_mut().find(|m| m.id == final_id) {
            inherit(target, live);
        }
    }
}

/// Move messages to another conversation id, rewriting ids that embed the old one.
pub(crate) fn retag_conversation(messages: &mut [UnifiedMessage], from: &str, to: &str) {
    for msg in messages {
        msg.conversation_id = to.to_string();
        for prefix in ["hist:", CONTENT_ID_PREFIX] {
            let scoped = format!("{prefix}{from}:");
            if let Some(rest) = msg.id.strip_prefix(&scoped) {
                msg.id = format!("{prefix}{to}:{rest}");
            }
        }
    }
}

#[cfg(test)]
#[path = "message_merge_test.rs"]
mod tests;
