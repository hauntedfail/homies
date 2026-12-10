//! Applies a finished turn (`message.complete`) to a direct chat without duplicating rows.

use homies_hermes::TurnReceipt;
use sha2::{Digest, Sha256};

use crate::dto_views::UnifiedMessage;
use crate::history_parse::row_message_id;
use crate::message_merge::{
    is_provisional, mark_submission_sent, next_seq, upsert_message, GENERIC_SENDER, LIVE_ID_PREFIX,
};
use crate::state::DirectChatRecord;

/// Final text and identifiers of a finished turn.
pub(crate) struct TurnOutcome<'a> {
    pub text: String,
    pub reasoning: Option<String>,
    pub receipt: &'a TurnReceipt,
    pub now: i64,
}

/// Seal the live stream into one assistant message and confirm the user row that started it.
///
/// The assistant message is upserted under the most durable id the event offers, so the same
/// completion delivered twice (or the same row arriving later through history) never duplicates.
pub(crate) fn apply_turn_complete(chat: &mut DirectChatRecord, outcome: TurnOutcome<'_>) {
    let TurnOutcome {
        text,
        reasoning,
        receipt,
        now,
    } = outcome;
    chat.running = false;
    let final_text = if text.is_empty() {
        std::mem::take(&mut chat.streaming_text)
    } else {
        chat.streaming_text.clear();
        text
    };
    let streamed_thinking = std::mem::take(&mut chat.streaming_thinking);
    let final_reasoning = reasoning.or(Some(streamed_thinking).filter(|t| !t.is_empty()));
    let tools = std::mem::take(&mut chat.tool_events);

    confirm_user_row(chat, receipt);

    if final_text.is_empty() && tools.is_empty() {
        return;
    }
    let (id, seq) = match (&receipt.message_id, receipt.assistant_row_id) {
        (Some(id), row) => (id.clone(), row.unwrap_or_else(|| next_seq(&chat.messages))),
        (None, Some(row)) => (row_message_id(row), row),
        (None, None) => (
            live_message_id(chat, receipt, &final_text),
            next_seq(&chat.messages),
        ),
    };
    chat.last_preview = Some(final_text.clone());
    chat.updated_at = now;
    let message = UnifiedMessage {
        id,
        conversation_id: chat.conversation_id.clone(),
        seq,
        role: "assistant".to_string(),
        sender_name: chat
            .profile
            .clone()
            .unwrap_or_else(|| GENERIC_SENDER.to_string()),
        text: final_text,
        reasoning: final_reasoning,
        tool_events: tools,
        timestamp: now,
        event_kind: "message.assistant".to_string(),
        admission_id: receipt.admission_id.clone(),
        ..UnifiedMessage::default()
    };
    upsert_message(&mut chat.messages, message);
}

/// Mark the optimistic user row of this turn as sent, binding it to its durable row when known.
fn confirm_user_row(chat: &mut DirectChatRecord, receipt: &TurnReceipt) {
    let user_row = receipt.user_row_id.map(|row| (row_message_id(row), row));
    let submission = receipt.submission_id.clone().or_else(|| {
        // Legacy gateways do not echo the submission: bind only an unambiguous pending row.
        let user_row_id = user_row.as_ref().map(|(id, _)| id.as_str())?;
        if chat.messages.iter().any(|m| m.id == user_row_id) {
            return None;
        }
        let mut pending = chat
            .messages
            .iter()
            .filter(|m| m.is_outgoing && is_provisional(m));
        let only = pending.next()?;
        if pending.next().is_some() {
            return None;
        }
        only.submission_id.clone()
    });
    if let Some(submission) = submission {
        mark_submission_sent(
            &mut chat.messages,
            &submission,
            receipt.admission_id.as_deref(),
            user_row,
        );
    }
}

/// Stable id for a live reply the gateway did not identify by transcript row.
fn live_message_id(chat: &DirectChatRecord, receipt: &TurnReceipt, text: &str) -> String {
    let sid = &chat.session_id;
    if let Some(seq) = receipt.event_seq {
        return format!("{LIVE_ID_PREFIX}{sid}:{seq}");
    }
    // No server identity at all: hash the reply with the turn it answers, so a repeated
    // delivery maps to the same id while an identical reply in a later turn does not.
    let turn = chat.messages.iter().filter(|m| m.role == "user").count();
    let mut hasher = Sha256::new();
    hasher.update((turn as u64).to_be_bytes());
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    format!("{LIVE_ID_PREFIX}{sid}:h:{}", hex::encode(&digest[..8]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message_merge::build_optimistic_message;

    fn chat_with_pending_send() -> DirectChatRecord {
        let mut chat = DirectChatRecord::new("dm:inst:s1", "local", "s1", "Chat");
        chat.profile = Some("yumeko".to_string());
        chat.running = true;
        chat.streaming_text = "streamed".to_string();
        chat.streaming_thinking = "thinking".to_string();
        chat.messages.push(build_optimistic_message(
            "dm:inst:s1",
            "hello",
            "sub-1",
            1,
            100,
            Vec::new(),
        ));
        chat
    }

    fn complete(chat: &mut DirectChatRecord, text: &str, receipt: &TurnReceipt) {
        apply_turn_complete(
            chat,
            TurnOutcome {
                text: text.to_string(),
                reasoning: None,
                receipt,
                now: 200,
            },
        );
    }

    fn ids(chat: &DirectChatRecord) -> Vec<&str> {
        chat.messages.iter().map(|m| m.id.as_str()).collect()
    }

    #[test]
    fn persisted_turn_binds_both_rows_to_their_durable_ids() {
        let mut chat = chat_with_pending_send();
        let receipt = TurnReceipt {
            submission_id: Some("sub-1".into()),
            user_row_id: Some(40),
            assistant_row_id: Some(42),
            admission_id: Some("adm-1".into()),
            ..Default::default()
        };
        complete(&mut chat, "done", &receipt);
        assert_eq!(ids(&chat), ["row:40", "row:42"]);
        assert_eq!(chat.messages[0].delivery_status.as_deref(), Some("sent"));
        assert_eq!(chat.messages[0].submission_id.as_deref(), Some("sub-1"));
        assert_eq!(chat.messages[1].seq, 42);
        assert_eq!(chat.messages[1].sender_name, "yumeko");
        assert_eq!(chat.messages[1].reasoning.as_deref(), Some("thinking"));
        assert!(!chat.running && chat.streaming_text.is_empty());

        // The same completion delivered again changes nothing.
        complete(&mut chat, "done", &receipt);
        assert_eq!(ids(&chat), ["row:40", "row:42"]);
    }

    #[test]
    fn completion_without_row_ids_uses_a_stable_live_id() {
        let mut chat = chat_with_pending_send();
        let by_event = TurnReceipt {
            event_seq: Some(88),
            ..Default::default()
        };
        complete(&mut chat, "done", &by_event);
        complete(&mut chat, "done", &by_event);
        assert_eq!(ids(&chat), ["client:sub-1", "dm-msg:s1:88"]);

        let mut bare = chat_with_pending_send();
        complete(&mut bare, "", &TurnReceipt::default());
        complete(&mut bare, "streamed", &TurnReceipt::default());
        assert_eq!(bare.messages.len(), 2);
        assert_eq!(bare.messages[1].text, "streamed");
        assert!(bare.messages[1].id.starts_with("dm-msg:s1:h:"));
    }

    #[test]
    fn legacy_completion_binds_only_an_unambiguous_pending_send() {
        let receipt = TurnReceipt {
            user_row_id: Some(40),
            ..Default::default()
        };
        let mut chat = chat_with_pending_send();
        complete(&mut chat, "done", &receipt);
        assert_eq!(chat.messages[0].id, "row:40");

        let mut two = chat_with_pending_send();
        two.messages.push(build_optimistic_message(
            "dm:inst:s1",
            "second",
            "sub-2",
            2,
            101,
            Vec::new(),
        ));
        complete(&mut two, "done", &receipt);
        assert!(two.messages.iter().all(|m| m.id != "row:40"));
    }

    #[test]
    fn empty_completion_adds_no_message() {
        let mut chat = DirectChatRecord::new("dm:inst:s1", "local", "s1", "Chat");
        complete(&mut chat, "", &TurnReceipt::default());
        assert!(chat.messages.is_empty());
    }
}
