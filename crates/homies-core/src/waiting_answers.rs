//! Duplicate-safe bookkeeping for answers to waiting cards.
//!
//! The waiting list is rebuilt from gateway snapshots, so a card's id can
//! outlive the item it described. A second click (or a retried dispatch after a
//! dropped response) must not send a second answer: approvals are consumed by
//! the gateway and a duplicate can only produce `not_waiting`. This records
//! which ids are in flight and which were already answered, so a repeat is a
//! no-op success rather than a spurious error.

use std::collections::{HashSet, VecDeque};

/// How many answered ids stay remembered. Waiting lists are small; this only
/// has to cover a client re-clicking a card it already answered.
const DONE_CAPACITY: usize = 256;

#[derive(Debug, Default)]
pub(crate) struct WaitingAnswers {
    in_flight: HashSet<String>,
    done: HashSet<String>,
    order: VecDeque<String>,
}

impl WaitingAnswers {
    /// Claim an answer. `false` means another dispatch is already running for
    /// this card, or it was answered already; either way the caller returns
    /// success without touching the gateway.
    pub(crate) fn begin(&mut self, item_id: &str) -> bool {
        if self.in_flight.contains(item_id) || self.done.contains(item_id) {
            return false;
        }
        self.in_flight.insert(item_id.to_string());
        true
    }

    /// Release the claim once the gateway answered (or refused). A completed
    /// answer is remembered; a failed one is not, so the user can retry.
    pub(crate) fn finish(&mut self, item_id: &str, answered: bool) {
        self.in_flight.remove(item_id);
        if !answered || self.done.contains(item_id) {
            return;
        }
        self.done.insert(item_id.to_string());
        self.order.push_back(item_id.to_string());
        while self.order.len() > DONE_CAPACITY {
            if let Some(old) = self.order.pop_front() {
                self.done.remove(&old);
            }
        }
    }

    /// Whether this card was answered already (used when the snapshot has
    /// already dropped it and a repeat click arrives).
    pub(crate) fn was_done(&self, item_id: &str) -> bool {
        self.done.contains(item_id)
    }
}

/// A gateway answer's status, from either `/calls/waiting/answer` or `/waiting/approval`.
pub(crate) fn answer_status(value: &serde_json::Value) -> &str {
    value
        .get("status")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
}

/// The gateway's own explanation, when it gave one.
pub(crate) fn answer_message(value: &serde_json::Value) -> Option<&str> {
    value
        .get("message")
        .and_then(serde_json::Value::as_str)
        .filter(|text| !text.trim().is_empty())
}

/// A refused or unconfirmed answer the user should see, worded for a desktop client.
pub(crate) fn answer_error(status: &str, message: Option<&str>) -> crate::error::CoreError {
    let detail = match status {
        "changed" => "Hermes is waiting on a different command in this chat now.",
        "refused" => "This approval can only be denied from here; approve it in Hermes.",
        "too_late" | "not_waiting" => "Hermes is no longer waiting on this.",
        "failed" => "Hermes did not pick the answer up in time; try again.",
        "unconfirmed" => "Hermes has not confirmed the answer yet; check the chat.",
        _ => "The gateway did not accept the answer.",
    };
    let text = message.filter(|m| !m.trim().is_empty()).unwrap_or(detail);
    match status {
        "too_late" | "not_waiting" => {
            crate::error::CoreError::NotFound(format!("{text} ({status})"))
        }
        _ => crate::error::CoreError::InvalidCommand(format!("{text} ({status})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_click_while_the_first_is_in_flight_is_a_no_op() {
        let mut answers = WaitingAnswers::default();
        assert!(answers.begin("direct:gw:req"));
        assert!(!answers.begin("direct:gw:req"));
        answers.finish("direct:gw:req", true);
        assert!(
            !answers.begin("direct:gw:req"),
            "answered cards stay answered"
        );
        assert!(answers.was_done("direct:gw:req"));
    }

    #[test]
    fn a_failed_answer_can_be_retried() {
        let mut answers = WaitingAnswers::default();
        assert!(answers.begin("item"));
        answers.finish("item", false);
        assert!(!answers.was_done("item"));
        assert!(answers.begin("item"));
    }

    #[test]
    fn remembered_answers_are_bounded() {
        let mut answers = WaitingAnswers::default();
        for index in 0..(DONE_CAPACITY + 10) {
            let id = format!("item-{index}");
            assert!(answers.begin(&id));
            answers.finish(&id, true);
        }
        assert!(!answers.was_done("item-0"));
        assert!(answers.was_done(&format!("item-{}", DONE_CAPACITY + 9)));
    }
}
