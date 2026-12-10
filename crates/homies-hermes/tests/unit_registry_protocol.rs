//! Unit tests for `FleetRegistry`, `AgentEndpoint`, and NDJSON JSON-RPC protocol parsing.

use homies_hermes::{
    notification_to_event, parse_conduit_connect_uri, parse_ndjson_frames, parse_ndjson_line,
    server_request_to_event, AgentEndpoint, FleetRegistry, GatewayAuthMode, GatewayEvent,
    HermesError, IncomingFrame, RpcId, RpcNotification, RpcRequest, ServerPromptKind,
    ServerPromptResponse,
};
use serde_json::json;

#[test]
fn endpoint_url_derivation_handles_schemes_paths_and_profiles() {
    let ep = AgentEndpoint::new("alpha", "Sister Alpha", "http://127.0.0.1:8787")
        .with_profile("research prod")
        .with_auth_mode(GatewayAuthMode::Password)
        .with_username("vvx");
    assert_eq!(
        ep.ticket_url().unwrap().as_str(),
        "http://127.0.0.1:8787/api/auth/ws-ticket"
    );
    assert_eq!(ep.ws_url().unwrap().as_str(), "ws://127.0.0.1:8787/api/ws");
    assert_eq!(
        ep.ws_url_with_query("ticket", "abc").unwrap().as_str(),
        "ws://127.0.0.1:8787/api/ws?ticket=abc"
    );

    let tls_ep = AgentEndpoint::new("beta", "Sister Beta", "https://fleet.example/hermes/");
    assert_eq!(
        tls_ep.ticket_url().unwrap().as_str(),
        "https://fleet.example/hermes/api/auth/ws-ticket"
    );
    assert_eq!(
        tls_ep.ws_url().unwrap().as_str(),
        "wss://fleet.example/hermes/api/ws"
    );
}

#[test]
fn conduit_connect_uri_parses_and_redacts_password() {
    let parsed = parse_conduit_connect_uri(
        "conduit://connect?url=https%3A%2F%2Fnode.example.ts.net%3A9120&username=alice&password=s3cr3t%21",
    )
    .unwrap();
    assert_eq!(parsed.base_http_url, "https://node.example.ts.net:9120");
    assert_eq!(parsed.username.as_deref(), Some("alice"));
    assert_eq!(parsed.password.as_deref(), Some("s3cr3t!"));
    let dbg = format!("{parsed:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("s3cr3t!"));
    assert!(parse_conduit_connect_uri("https://example.com").is_err());
}

#[test]
fn endpoint_validation_rejects_bad_urls_and_embedded_credentials() {
    let bad_scheme = AgentEndpoint::new("x", "Bad", "ftp://127.0.0.1:21");
    assert!(matches!(
        bad_scheme.validate(),
        Err(HermesError::InvalidEndpoint(_))
    ));

    let embedded_cred = AgentEndpoint::new("y", "Leak", "https://user:pass@example.com");
    assert!(matches!(
        embedded_cred.validate(),
        Err(HermesError::InvalidEndpoint(_))
    ));

    let empty_id = AgentEndpoint::new("   ", "Empty ID", "http://127.0.0.1:8080");
    assert!(matches!(
        empty_id.validate(),
        Err(HermesError::InvalidEndpoint(_))
    ));
}

#[test]
fn fleet_registry_crud_and_json_roundtrip_without_tokens() {
    let mut reg = FleetRegistry::new();
    let alpha = AgentEndpoint::new("alpha", "Alpha", "http://127.0.0.1:8001")
        .with_profile("default")
        .with_role_tag("coordinator");
    let beta = AgentEndpoint::new("beta", "Beta", "https://beta.ts.net")
        .with_enabled(false)
        .with_role_tag("researcher");

    reg.add(alpha.clone()).unwrap();
    reg.add(beta.clone()).unwrap();
    assert!(matches!(
        reg.add(alpha.clone()),
        Err(HermesError::InvalidEndpoint(_))
    ));

    assert_eq!(reg.len(), 2);
    assert_eq!(reg.enabled_endpoints().len(), 1);
    assert_eq!(
        reg.find("alpha").unwrap().role_tag.as_deref(),
        Some("coordinator")
    );

    let updated_beta = beta.with_enabled(true);
    reg.update(updated_beta).unwrap();
    assert_eq!(reg.enabled_endpoints().len(), 2);

    let json = reg.to_json().unwrap();
    assert!(!json.contains("token"));
    let restored = FleetRegistry::from_json(&json).unwrap();
    assert_eq!(restored, reg);

    let removed = reg.remove("alpha").unwrap();
    assert_eq!(removed.id, "alpha");
    assert_eq!(reg.len(), 1);
}

#[test]
fn ndjson_parser_handles_single_multiline_and_pretty_frames() {
    let single = r#"{"jsonrpc":"2.0","method":"message.delta","params":{"text":"hello"}}"#;
    let parsed = parse_ndjson_line(single).unwrap();
    assert!(matches!(parsed, IncomingFrame::Notification(_)));

    let multi = concat!(
        r#"{"jsonrpc":"2.0","method":"thinking.delta","params":{"run_id":"r1","text":"plan"}}"#,
        "\r\n",
        r#"{"jsonrpc":"2.0","id":"srq-7","method":"sudo","params":{"prompt":"Enter sudo"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":42,"result":{"ok":true}}"#,
        "\n"
    );
    let frames = parse_ndjson_frames(multi).unwrap();
    assert_eq!(frames.len(), 3);
    assert!(matches!(frames[0], IncomingFrame::Notification(_)));
    assert!(matches!(frames[1], IncomingFrame::ServerRequest(_)));
    assert!(matches!(frames[2], IncomingFrame::Response(_)));

    let pretty = "{\n  \"jsonrpc\": \"2.0\",\n  \"method\": \"request.cancel\",\n  \"params\": {\"request_id\": \"srq-7\", \"reason\": \"timeout\"}\n}";
    let pretty_frames = parse_ndjson_frames(pretty).unwrap();
    assert_eq!(pretty_frames.len(), 1);
    if let IncomingFrame::Notification(notif) = pretty_frames.into_iter().next().unwrap() {
        let ev = notification_to_event(notif).unwrap();
        assert_eq!(
            ev,
            GatewayEvent::RequestCancelled {
                request_id: "srq-7".to_string(),
                reason: Some("timeout".to_string()),
            }
        );
    } else {
        panic!("expected notification frame");
    }
}

#[test]
fn server_request_kinds_and_response_serialization() {
    for (method, expected_kind) in [
        ("approval", ServerPromptKind::Approval),
        ("request.clarify", ServerPromptKind::Clarify),
        ("sudo", ServerPromptKind::Sudo),
        ("secret", ServerPromptKind::Secret),
        (
            "custom.prompt",
            ServerPromptKind::Other("custom.prompt".into()),
        ),
    ] {
        let req = RpcRequest::new(
            RpcId::from("srq-9"),
            method,
            Some(json!({
                "prompt": "Confirm action",
                "options": ["yes", {"label": "no"}]
            })),
        );
        let ev = server_request_to_event(req);
        match ev {
            GatewayEvent::ServerRequest(prompt) => {
                assert_eq!(prompt.id, "srq-9");
                assert_eq!(prompt.kind, expected_kind);
                assert_eq!(prompt.prompt, "Confirm action");
                assert_eq!(prompt.options, vec!["yes".to_string(), "no".to_string()]);
            }
            other => panic!("expected ServerRequest, got {other:?}"),
        }
    }

    let reply = ServerPromptResponse::new("srq-9", json!({"approved": true}));
    let line = reply.to_ndjson_line().unwrap();
    assert!(line.ends_with('\n'));
    let back = parse_ndjson_line(&line).unwrap();
    match back {
        IncomingFrame::Response(resp) => {
            assert_eq!(resp.id, RpcId::String("srq-9".to_string()));
            assert_eq!(resp.result, Some(json!({"approved": true})));
            assert!(resp.error.is_none());
        }
        other => panic!("expected Response, got {other:?}"),
    }
}

#[test]
fn ndjson_parser_rejects_malformed_and_invalid_version_frames() {
    assert!(matches!(
        parse_ndjson_line(""),
        Err(HermesError::Protocol(_))
    ));
    assert!(matches!(
        parse_ndjson_line(r#"{"jsonrpc":"1.0","method":"x"}"#),
        Err(HermesError::Protocol(_))
    ));
    assert!(matches!(
        parse_ndjson_line(r#"{"method":"missing_version"}"#),
        Err(HermesError::Protocol(_))
    ));
    let raw_notif = RpcNotification::new("custom.event", Some(json!({"k": 1})));
    assert_eq!(
        notification_to_event(raw_notif).unwrap(),
        GatewayEvent::RawNotification {
            method: "custom.event".to_string(),
            params: json!({"k": 1}),
        }
    );

    let canonical_delta = RpcNotification::new(
        "event",
        Some(json!({
            "type": "message.delta",
            "session_id": "sess-9",
            "payload": { "text": null },
            "seq": 12
        })),
    );
    assert_eq!(
        notification_to_event(canonical_delta).unwrap(),
        GatewayEvent::MessageDelta {
            run_id: None,
            session_id: Some("sess-9".to_string()),
            text: String::new(),
            segment_break: true,
        }
    );
}

#[test]
fn ticket_response_debug_redacts_ticket_value() {
    use homies_hermes::TicketResponse;

    let resp = TicketResponse {
        ticket: "single-use-secret-ticket-98765".to_string(),
        expires_in: Some(60),
    };
    let dbg = format!("{resp:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains("single-use-secret-ticket-98765"));
}

#[test]
fn profile_list_metadata_and_legacy_defaults() {
    use homies_hermes::ProfileInfo;
    use serde_json::json;

    let profile: ProfileInfo = serde_json::from_value(json!({
        "name": "worker", "has_avatar": true, "description": "Builds releases",
        "bot_title": "Builder", "ui_meta": {"hermes-bots": {"title": "Builder"}},
        "ui_meta_revisions": {"hermes-bots": 2}, "future_flag": true
    }))
    .unwrap();
    assert!(profile.has_avatar);
    assert_eq!(profile.description, "Builds releases");
    assert_eq!(profile.bot_title.as_deref(), Some("Builder"));
    assert_eq!(profile.ui_meta.unwrap()["hermes-bots"]["title"], "Builder");
    assert_eq!(profile.ui_meta_revisions.unwrap()["hermes-bots"], 2);
    assert_eq!(profile.extra["future_flag"], true);

    let legacy: ProfileInfo = serde_json::from_value(json!({"name": "worker"})).unwrap();
    assert!(!legacy.has_avatar);
    assert!(legacy.description.is_empty() && legacy.ui_meta.is_none());
}
