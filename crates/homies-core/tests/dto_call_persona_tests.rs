//! Wire contracts shared with the desktop UI.

use homies_core::{CoreCommand, CoreEvent};
use serde_json::{json, Value};

#[test]
fn persona_subagent_and_call_commands_round_trip() {
    for wire in [
        json!({"command":"update_profile_persona", "gateway_id":"g", "profile":"p",
            "display_name":"P", "description":"Research", "soul":"# Researcher", "title":"Lead",
            "avatar_data_url":"data:image/png;base64,AA==", "clear_avatar":false}),
        json!({"command":"steer_subagent", "gateway_id":"g", "subagent_id":"s", "message":"Check the build"}),
        json!({"command":"interrupt_subagent", "gateway_id":"g", "subagent_id":"s"}),
        json!({"command":"poll_call_rings", "gateway_id":"g", "after":123.5}),
        json!({"command":"answer_conduit_call", "gateway_id":"g", "call_id":"c", "session_ids":["s"], "hold_s":30}),
        json!({"command":"decline_conduit_call", "gateway_id":"g", "call_id":"c", "session_ids":["s"],
            "outcome":"missed", "title":"Build", "reason":"Away", "age_s":12.5}),
        json!({"command":"request_conduit_call", "conversation_id":"dm:g:s", "reason":"Review the build"}),
        json!({"command":"test_conduit_call", "gateway_id":"g"}),
    ] {
        let decoded: CoreCommand = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), wire);
    }
}

#[test]
fn call_session_ids_and_persona_clear_flag_are_optional() {
    fn decode(wire: Value) -> Value {
        let command: CoreCommand = serde_json::from_value(wire).unwrap();
        serde_json::to_value(command).unwrap()
    }
    let answer = decode(
        json!({"command":"answer_conduit_call", "gateway_id":"g", "call_id":"c", "hold_s":30}),
    );
    let decline = decode(
        json!({"command":"decline_conduit_call", "gateway_id":"g", "call_id":"c",
        "outcome":"declined", "title":"Build", "reason":"Busy", "age_s":0}),
    );
    assert_eq!(answer["session_ids"], json!([]));
    assert_eq!(decline["session_ids"], json!([]));
    let persona =
        decode(json!({"command":"update_profile_persona", "gateway_id":"g", "profile":"p"}));
    assert_eq!(persona["clear_avatar"], false);
}

#[test]
fn call_events_round_trip() {
    for wire in [
        json!({"event":"call_rings_received", "gateway_id":"g", "rings":[{"id":"c","state":"ringing"}], "now":123.5, "paired":true}),
        json!({"event":"call_state_changed", "gateway_id":"g", "call_id":"c", "state":"answered"}),
    ] {
        let decoded: CoreEvent = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), wire);
    }
}
