//! Unit tests for applying gateway events to the state: every terminal path ends the turn,
//! late and repeated events change nothing.

use homies_hermes::{GatewayEvent, GatewayReadyPayload, TurnReceipt};

use super::*;
use crate::state::GatewayRuntimeState;

const CHAT: &str = "dm:inst:s1";
const OTHER_CHAT: &str = "dm:inst:s2";

fn gateway(instance: &str) -> GatewayRuntimeState {
    GatewayRuntimeState {
        instance_id: Some(instance.to_string()),
        connected: true,
        session_authority: true,
        ..Default::default()
    }
}

/// One backend (`inst`) reached through `local`, with chats `s1` and `s2`, plus an unrelated
/// gateway `elsewhere`.
fn state() -> AppState {
    let mut st = AppState::new(false);
    st.gateways.insert("local".into(), gateway("inst"));
    st.gateways.insert("elsewhere".into(), gateway("inst-2"));
    for (key, sid) in [(CHAT, "s1"), (OTHER_CHAT, "s2")] {
        st.direct_chats.insert(
            key.to_string(),
            DirectChatRecord::new(key, "local", sid, "Chat"),
        );
    }
    st
}

fn apply(st: &mut AppState, event: GatewayEvent) -> EventEffects {
    apply_gateway_event(st, "local", event, 200)
}

fn start(sid: &str, run: Option<&str>) -> GatewayEvent {
    GatewayEvent::MessageStart {
        run_id: run.map(str::to_string),
        session_id: Some(sid.to_string()),
        display_kind: None,
        text: None,
    }
}

fn delta(sid: &str, run: Option<&str>, text: &str) -> GatewayEvent {
    GatewayEvent::MessageDelta {
        run_id: run.map(str::to_string),
        session_id: Some(sid.to_string()),
        text: text.to_string(),
        segment_break: false,
    }
}

fn thinking(sid: &str, text: &str) -> GatewayEvent {
    GatewayEvent::ThinkingDelta {
        run_id: None,
        session_id: Some(sid.to_string()),
        text: text.to_string(),
    }
}

fn complete(sid: &str, text: &str, status: &str, error: Option<&str>) -> GatewayEvent {
    GatewayEvent::MessageComplete {
        session_id: Some(sid.to_string()),
        text: text.to_string(),
        reasoning: None,
        status: status.to_string(),
        error: error.map(str::to_string),
        receipt: TurnReceipt::default(),
    }
}

fn run_status(run: &str, status: &str, detail: Option<&str>) -> GatewayEvent {
    GatewayEvent::RunStatus {
        run_id: run.to_string(),
        status: status.to_string(),
        detail: detail.map(str::to_string),
    }
}

fn chat<'a>(st: &'a AppState, key: &str) -> &'a DirectChatRecord {
    &st.direct_chats[key]
}

fn is_idle(chat: &DirectChatRecord) -> bool {
    !chat.running
        && chat.streaming_text.is_empty()
        && chat.streaming_thinking.is_empty()
        && chat.tool_events.is_empty()
}

fn texts(chat: &DirectChatRecord) -> Vec<&str> {
    chat.messages.iter().map(|m| m.text.as_str()).collect()
}

#[test]
fn completion_ends_the_turn_whatever_its_status() {
    for status in ["complete", "error", "interrupted", "anything-else"] {
        let mut st = state();
        assert!(apply(&mut st, start("s1", None)).changed);
        apply(&mut st, thinking("s1", "hmm"));
        apply(&mut st, delta("s1", None, "partial"));
        assert!(chat(&st, CHAT).running);
        let fx = apply(&mut st, complete("s1", "", status, None));
        assert!(fx.changed && fx.refresh_open);
        assert!(is_idle(chat(&st, CHAT)), "{status}");
        assert_eq!(texts(chat(&st, CHAT)), ["partial"], "{status}");
    }
}

#[test]
fn late_and_repeated_events_do_not_revive_a_finished_turn() {
    let mut st = state();
    apply(&mut st, start("s1", None));
    apply(&mut st, delta("s1", None, "answer"));
    apply(&mut st, complete("s1", "answer", "complete", None));
    let sealed = chat(&st, CHAT).messages.clone();

    assert_eq!(
        apply(&mut st, delta("s1", None, " late")),
        EventEffects::default()
    );
    assert_eq!(
        apply(&mut st, thinking("s1", "late")),
        EventEffects::default()
    );
    let late_tool = GatewayEvent::ToolResult {
        run_id: None,
        session_id: Some("s1".into()),
        call_id: "c1".into(),
        name: "terminal".into(),
        output: serde_json::json!({}),
        is_error: false,
    };
    assert_eq!(apply(&mut st, late_tool), EventEffects::default());
    let late_interim = GatewayEvent::MessageInterim {
        session_id: Some("s1".into()),
        text: "late".into(),
        already_streamed: false,
    };
    assert_eq!(apply(&mut st, late_interim), EventEffects::default());
    apply(&mut st, complete("s1", "answer", "complete", None));
    assert!(is_idle(chat(&st, CHAT)));
    assert_eq!(chat(&st, CHAT).messages, sealed);
}

#[test]
fn interim_text_becomes_the_reply_when_the_completion_carries_none() {
    let mut st = state();
    apply(&mut st, start("s1", None));
    let interim = GatewayEvent::MessageInterim {
        session_id: Some("s1".into()),
        text: "Interim answer".into(),
        already_streamed: false,
    };
    assert!(apply(&mut st, interim).changed);
    apply(&mut st, complete("s1", "", "complete", None));
    assert_eq!(texts(chat(&st, CHAT)), ["Interim answer"]);
}

#[test]
fn failed_completion_without_text_leaves_one_visible_notice() {
    let mut st = state();
    apply(&mut st, start("s1", None));
    apply(&mut st, thinking("s1", "hmm"));
    for _ in 0..2 {
        apply(
            &mut st,
            complete("s1", "", "error", Some("model overloaded")),
        );
        assert!(is_idle(chat(&st, CHAT)));
        assert_eq!(texts(chat(&st, CHAT)), ["Turn failed: model overloaded"]);
    }
    // An error status without any detail still explains the empty turn.
    apply(&mut st, start("s2", None));
    apply(&mut st, complete("s2", "", "error", None));
    assert_eq!(chat(&st, OTHER_CHAT).messages.len(), 1);
    assert!(chat(&st, OTHER_CHAT).messages[0]
        .text
        .starts_with("Turn failed: "));
}

#[test]
fn terminal_run_status_seals_the_chat_following_that_run() {
    let mut st = state();
    apply(&mut st, start("s1", None));
    apply(&mut st, delta("s1", Some("run-1"), "All clear."));
    apply(&mut st, start("s2", Some("run-2")));
    assert_eq!(chat(&st, CHAT).run_id.as_deref(), Some("run-1"));

    assert_eq!(
        apply(&mut st, run_status("run-1", "running", None)),
        EventEffects::default()
    );
    let fx = apply(&mut st, run_status("run-1", "completed", None));
    assert!(fx.changed && fx.refresh_open);
    assert!(is_idle(chat(&st, CHAT)));
    assert_eq!(texts(chat(&st, CHAT)), ["All clear."]);
    assert_eq!(chat(&st, CHAT).last_completed_run.as_deref(), Some("run-1"));
    assert!(chat(&st, OTHER_CHAT).running, "another run's status");

    // Delivered again, and followed by a late delta of the same run: nothing moves, and the
    // only chat still running is not mistaken for that run.
    let sealed = chat(&st, CHAT).messages.clone();
    assert_eq!(
        apply(&mut st, run_status("run-1", "completed", None)),
        EventEffects::default()
    );
    assert_eq!(
        apply(&mut st, delta("s1", Some("run-1"), "late")),
        EventEffects::default()
    );
    assert!(is_idle(chat(&st, CHAT)));
    assert_eq!(chat(&st, CHAT).messages, sealed);
    assert!(chat(&st, OTHER_CHAT).running);
}

#[test]
fn run_status_without_a_known_run_seals_only_an_unambiguous_running_chat() {
    let mut st = state();
    apply(&mut st, start("s1", None));
    apply(&mut st, start("s2", None));
    assert_eq!(
        apply(&mut st, run_status("run-9", "failed", Some("boom"))),
        EventEffects::default(),
        "two candidates"
    );
    apply(&mut st, complete("s2", "ok", "complete", None));

    assert!(apply(&mut st, run_status("run-9", "failed", Some("boom"))).changed);
    assert!(is_idle(chat(&st, CHAT)));
    assert_eq!(texts(chat(&st, CHAT)), ["Turn failed: boom"]);
    assert_eq!(chat(&st, CHAT).last_completed_run.as_deref(), Some("run-9"));

    // A status seen through an unrelated gateway never touches this backend's chats.
    apply(&mut st, start("s1", None));
    let fx = apply_gateway_event(
        &mut st,
        "elsewhere",
        run_status("run-10", "done", None),
        200,
    );
    assert_eq!(fx, EventEffects::default());
    assert!(chat(&st, CHAT).running);
}

#[test]
fn reconnect_signals_seal_open_turns_and_ask_for_a_sync() {
    let gap = GatewayEvent::ReplayGap {
        replay_epoch: None,
        latest_seq: Some(9),
    };
    for signal in [GatewayEvent::Ready(GatewayReadyPayload::default()), gap] {
        let mut st = state();
        apply(&mut st, start("s1", None));
        apply(&mut st, thinking("s1", "hmm"));
        apply(&mut st, delta("s1", None, "half an ans"));
        apply(&mut st, start("s2", None));

        let fx = apply(&mut st, signal.clone());
        assert!(fx.changed && fx.sync_gateway);
        assert!(is_idle(chat(&st, CHAT)) && is_idle(chat(&st, OTHER_CHAT)));
        assert_eq!(texts(chat(&st, CHAT)), ["half an ans"]);
        assert!(chat(&st, OTHER_CHAT).messages.is_empty());

        // Deltas of the interrupted turn stay out until the sync says it is still running.
        assert_eq!(
            apply(&mut st, delta("s1", None, "wer")),
            EventEffects::default()
        );
        assert!(apply(&mut st, signal).sync_gateway);
        assert_eq!(texts(chat(&st, CHAT)), ["half an ans"]);

        // The completion then replaces the sealed partial reply.
        apply(&mut st, complete("s1", "half an answer", "complete", None));
        assert_eq!(texts(chat(&st, CHAT)), ["half an answer"]);
    }
}
