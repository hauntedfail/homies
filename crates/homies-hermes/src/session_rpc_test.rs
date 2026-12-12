//! Unit and loopback WebSocket tests for `session.create` and `session.interrupt`.

use std::sync::{Arc, Mutex};

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

use super::*;
use crate::auth::{GatewayCredentials, GatewayHttpClient, WsAuth};
use crate::client::GatewayClient;
use crate::protocol::{IncomingFrame, RpcResponse};
use crate::registry::AgentEndpoint;

type RecordedCalls = Arc<Mutex<Vec<(String, Value)>>>;

fn runtime_with(sources: Vec<&str>, parameters: Vec<&str>) -> RuntimeDescription {
    RuntimeDescription {
        instance_id: "inst-1".into(),
        session_create: json!({
            "sources": sources,
            "parameters": parameters,
        }),
        ..Default::default()
    }
}

async fn accept_gateway_ws(
    listener: &TcpListener,
    session_authority: bool,
) -> tokio_tungstenite::WebSocketStream<tokio::net::TcpStream> {
    let (stream, _) = listener.accept().await.unwrap();
    // Echo the client's requested subprotocol, as a real Hermes gateway does.
    let mut ws = tokio_tungstenite::accept_hdr_async(
        stream,
        |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
         mut resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
            if let Some(proto) = req.headers().get("sec-websocket-protocol") {
                if let Ok(value) = proto.to_str() {
                    let first = value.split(',').next().unwrap_or("").trim();
                    if !first.is_empty() {
                        if let Ok(hv) = first.parse() {
                            resp.headers_mut().insert("sec-websocket-protocol", hv);
                        }
                    }
                }
            }
            Ok(resp)
        },
    )
    .await
    .unwrap();
    let ready = json!({
        "jsonrpc": "2.0",
        "method": "gateway.ready",
        "params": {"session_authority": session_authority}
    });
    ws.send(Message::Text(format!("{ready}\n").into()))
        .await
        .unwrap();
    ws
}

async fn connect_gateway(
    addr: std::net::SocketAddr,
) -> (GatewayHttpClient, GatewayClient, GatewayConnection) {
    let ep = AgentEndpoint::new("gw", "GW", format!("http://{addr}"));
    let http = GatewayHttpClient::new(ep, GatewayCredentials::default()).unwrap();
    let client = GatewayClient::new().unwrap();
    let conn = client
        .connect_with_http(&http, &WsAuth::Token(String::new()))
        .await
        .unwrap();
    (http, client, conn)
}

async fn spawn_recording_gateway(
    session_authority: bool,
    expected_calls: usize,
    first_sid: &'static str,
) -> (
    std::net::SocketAddr,
    RecordedCalls,
    tokio::task::JoinHandle<()>,
) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let calls: RecordedCalls = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&calls);

    let server = tokio::spawn(async move {
        let mut ws = accept_gateway_ws(&listener, session_authority).await;
        let mut handled = 0usize;

        while let Some(Ok(Message::Text(txt))) = ws.next().await {
            for frame in crate::protocol::parse_ndjson_frames(&txt).unwrap() {
                if let IncomingFrame::ServerRequest(req) = frame {
                    let params = req.params.clone().unwrap_or(Value::Null);
                    let forbidden_key = if session_authority {
                        "idempotency_key"
                    } else {
                        "request_id"
                    };
                    if req.method == "session.create" && params.get(forbidden_key).is_some() {
                        let err = json!({
                            "jsonrpc": "2.0",
                            "id": req.id,
                            "error": {"code": 4000, "message": "extra_forbidden"}
                        });
                        let line = format!("{err}\n");
                        ws.send(Message::Text(line.into())).await.unwrap();
                        continue;
                    }
                    recorded.lock().unwrap().push((req.method.clone(), params));
                    if expected_calls == 0 {
                        let _ = ws.send(Message::Close(None)).await;
                        return;
                    }
                    handled += 1;
                    let sid = if handled == 1 {
                        first_sid.to_string()
                    } else {
                        format!("rt-{handled}")
                    };
                    let result = match req.method.as_str() {
                        "session.create" => json!({
                            "session_id": sid,
                            "stored_session_id": null
                        }),
                        "config.set" | "session.interrupt" => json!({"ok": true}),
                        other => panic!("unexpected rpc {other}"),
                    };
                    let resp = RpcResponse::ok(req.id, result).to_ndjson_line().unwrap();
                    ws.send(Message::Text(resp.into())).await.unwrap();
                    if handled == expected_calls {
                        return;
                    }
                }
            }
        }
    });

    (addr, calls, server)
}

#[test]
fn session_create_sends_request_id_and_advertised_keys_only() {
    let rt = runtime_with(vec!["tui", "desktop"], vec!["title", "model"]);
    let plan = build_session_create_params(
        Some(&rt),
        Some(" req-1 "),
        Some(" My Chat "),
        Some("yumeko"),
        Some("gpt-5"),
        Some("high"),
    );
    assert_eq!(
        plan.params,
        json!({
            "source": "desktop",
            "request_id": "req-1",
            "title": "My Chat",
            "model": "gpt-5",
        })
    );
    assert!(plan.params.get("profile").is_none());
    assert!(plan.params.get("reasoning").is_none());
    assert_eq!(plan.deferred_reasoning.as_deref(), Some("high"));
}

#[test]
fn session_create_omits_unchecked_reasoning_when_runtime_unknown() {
    let plan = build_session_create_params(
        None,
        Some("req-2"),
        None,
        Some("yumeko"),
        Some("gpt-5"),
        Some("medium"),
    );
    assert_eq!(
        plan.params,
        json!({
            "source": "gui",
            "request_id": "req-2",
            "profile": "yumeko",
            "model": "gpt-5",
        })
    );
    assert!(plan.params.get("reasoning").is_none());
    assert_eq!(plan.deferred_reasoning.as_deref(), Some("medium"));
}

#[test]
fn session_create_sends_reasoning_when_explicitly_advertised() {
    let rt = runtime_with(vec!["gui"], vec!["title", "profile", "model", "reasoning"]);
    let plan = build_session_create_params(
        Some(&rt),
        Some("req-3"),
        Some("Chat"),
        Some("work"),
        Some("gpt-5"),
        Some("high"),
    );
    assert_eq!(
        plan.params,
        json!({
            "source": "gui",
            "request_id": "req-3",
            "title": "Chat",
            "profile": "work",
            "model": "gpt-5",
            "reasoning": "high",
        })
    );
    assert_eq!(plan.deferred_reasoning, None);
}

#[test]
fn session_create_plan_uses_idempotency_key_or_omits_blank_when_non_authority() {
    let plan = build_session_create_params(
        None,
        Some(" uuid-42 "),
        Some(" Direct "),
        Some(" yumeko "),
        Some(" gpt-5 "),
        Some(" high "),
    )
    .with_session_authority(false);
    assert_eq!(
        plan.params,
        json!({
            "source": "gui", "idempotency_key": "uuid-42",
            "title": "Direct", "profile": "yumeko", "model": "gpt-5",
        })
    );
    assert!(plan.params.get("request_id").is_none());
    assert_eq!(plan.deferred_reasoning.as_deref(), Some("high"));

    for empty_id in [Some("   "), None] {
        let omitted = build_session_create_params(
            None,
            empty_id,
            Some("Untitled"),
            Some("yumeko"),
            Some("gpt-5"),
            None,
        )
        .with_session_authority(false);
        assert_eq!(
            omitted.params,
            json!({
                "source": "gui", "title": "Untitled", "profile": "yumeko", "model": "gpt-5",
            })
        );
        assert!(omitted.params.get("idempotency_key").is_none());
        assert!(omitted.params.get("request_id").is_none());
    }
}

#[tokio::test]
async fn session_create_applies_deferred_reasoning_via_config_set_over_ws() {
    let (addr, calls, server) = spawn_recording_gateway(true, 2, "rt-77").await;
    let (_http, _client, conn) = connect_gateway(addr).await;
    conn.set_runtime_description(runtime_with(
        vec!["desktop", "gui"],
        vec!["title", "profile", "model"],
    ));

    let created = conn
        .session_create(
            Some("req-ws-1"),
            Some("Research"),
            Some("yumeko"),
            Some("gpt-5"),
            Some("high"),
        )
        .await
        .unwrap();
    assert_eq!(created["session_id"], "rt-77");

    conn.close().await.unwrap();
    server.await.unwrap();

    let log = calls.lock().unwrap();
    assert_eq!(log.len(), 2);
    let expected_create = json!({
        "source": "desktop", "request_id": "req-ws-1",
        "title": "Research", "profile": "yumeko", "model": "gpt-5",
    });
    assert_eq!(log[0], ("session.create".to_string(), expected_create));
    let expected_cfg = json!({
        "session_id": "rt-77", "key": "reasoning", "value": "high", "profile": "yumeko",
    });
    assert_eq!(log[1], ("config.set".to_string(), expected_cfg));
}

#[tokio::test]
async fn session_create_authority_without_metadata_uses_request_id_over_ws() {
    let (addr, calls, server) = spawn_recording_gateway(true, 2, "rt-1").await;
    let (_http, _client, conn) = connect_gateway(addr).await;
    let created = conn
        .session_create(
            Some("uuid-auth-1"),
            Some("Ops"),
            Some("yumeko"),
            Some("gpt-5"),
            Some("medium"),
        )
        .await
        .unwrap();
    assert_eq!(created["session_id"], "rt-1");
    conn.close().await.unwrap();
    server.await.unwrap();

    let log = calls.lock().unwrap();
    assert_eq!(log.len(), 2);
    let expected_create = json!({
        "source": "gui", "request_id": "uuid-auth-1",
        "title": "Ops", "profile": "yumeko", "model": "gpt-5",
    });
    assert_eq!(log[0], ("session.create".to_string(), expected_create));
    let expected_cfg = json!({
        "session_id": "rt-1", "key": "reasoning", "value": "medium", "profile": "yumeko",
    });
    assert_eq!(log[1], ("config.set".to_string(), expected_cfg));
}

#[tokio::test]
async fn session_create_non_authority_without_metadata_uses_idempotency_key_over_ws() {
    let (addr, calls, server) = spawn_recording_gateway(false, 3, "rt-1").await;
    let (_http, _client, conn) = connect_gateway(addr).await;
    let first = conn
        .session_create(
            Some(" uuid-na-1 "),
            Some("Direct"),
            Some("yumeko"),
            Some("gpt-5"),
            Some("high"),
        )
        .await
        .unwrap();
    assert_eq!(first["session_id"], "rt-1");
    let second = conn
        .session_create(
            Some("   "),
            Some("Quick Chat"),
            Some("yumeko"),
            Some("gpt-5"),
            None,
        )
        .await
        .unwrap();
    assert_eq!(second["session_id"], "rt-3");
    conn.close().await.unwrap();
    server.await.unwrap();

    let log = calls.lock().unwrap();
    assert_eq!(log.len(), 3);
    let expected_first = json!({
        "source": "gui", "idempotency_key": "uuid-na-1",
        "title": "Direct", "profile": "yumeko", "model": "gpt-5",
    });
    assert_eq!(log[0], ("session.create".to_string(), expected_first));
    let expected_cfg = json!({
        "session_id": "rt-1", "key": "reasoning", "value": "high", "profile": "yumeko",
    });
    assert_eq!(log[1], ("config.set".to_string(), expected_cfg));
    let expected_second = json!({
        "source": "gui", "title": "Quick Chat", "profile": "yumeko", "model": "gpt-5",
    });
    assert_eq!(log[2], ("session.create".to_string(), expected_second));
}

#[tokio::test]
async fn session_create_does_not_retry_on_transport_error() {
    let (addr, calls, server) = spawn_recording_gateway(false, 0, "rt-1").await;
    let (_http, _client, conn) = connect_gateway(addr).await;
    conn.set_runtime_description(runtime_with(
        vec!["desktop", "gui"],
        vec!["title", "profile", "model", "reasoning"],
    ));
    let err = conn
        .session_create(
            Some("uuid-drop-1"),
            Some("Chat"),
            Some("work"),
            Some("gpt-5"),
            Some("low"),
        )
        .await;
    assert!(err.is_err());
    server.await.unwrap();

    let log = calls.lock().unwrap();
    assert_eq!(log.len(), 1);
    let expected = json!({
        "source": "desktop", "idempotency_key": "uuid-drop-1",
        "title": "Chat", "profile": "work", "model": "gpt-5", "reasoning": "low",
    });
    assert_eq!(log[0], ("session.create".to_string(), expected));
}

#[test]
fn session_interrupt_passes_profile_on_canonical_and_legacy() {
    assert_eq!(
        build_session_interrupt_params(true, "s-1", 4, Some(" yumeko ")),
        json!({
            "session_id": "s-1",
            "execution_generation": 4,
            "profile": "yumeko",
        })
    );
    assert_eq!(
        build_session_interrupt_params(false, "s-1", 4, Some("yumeko")),
        json!({
            "session_id": "s-1",
            "profile": "yumeko",
        })
    );
    assert_eq!(
        build_session_interrupt_params(true, "s-1", 4, Some("  ")),
        json!({
            "session_id": "s-1",
            "execution_generation": 4,
        })
    );
}

#[tokio::test]
async fn session_interrupt_rpc_sends_profile_over_ws() {
    let (addr, calls, server) = spawn_recording_gateway(true, 1, "rt-1").await;
    let (_http, _client, conn) = connect_gateway(addr).await;

    let res = conn
        .session_interrupt("s-9", 5, Some("work"))
        .await
        .unwrap();
    assert_eq!(res["ok"], true);

    conn.close().await.unwrap();
    server.await.unwrap();

    let log = calls.lock().unwrap();
    assert_eq!(log.len(), 1);
    let expected = json!({
        "session_id": "s-9", "execution_generation": 5, "profile": "work",
    });
    assert_eq!(log[0], ("session.interrupt".to_string(), expected));
}
