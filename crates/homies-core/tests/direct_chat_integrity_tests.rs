//! Offline end-to-end checks for canonical instance identity, alias dedupe, idempotent
//! send/ingest/order, live refresh of the open chat, and the attachment foundation.
//!
//! One in-process mock Hermes backend is served on two ports, standing in for a local gateway
//! and a remote alias of the same instance.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use homies_core::{
    AppStateSnapshot, AttachmentInput, CoreCommand, CoreEvent, HomiesEngine, LocalIndexStore,
    UnifiedMessage,
};
use homies_hermes::{
    parse_ndjson_frames, AgentEndpoint, GatewayAuthMode, IncomingFrame, RpcNotification,
    RpcResponse, GATEWAY_SUBPROTOCOL,
};
use homies_security::{KeyStore, MasterKey, MemoryKeyStore};
use serde_json::{json, Value};
use tempfile::{tempdir, TempDir};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::http::header::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR-not-a-real-image";

/// One Hermes backend: a single transcript for session `s1`, reachable through any alias.
#[derive(Default)]
struct Backend {
    /// Empty means the gateway predates `runtime.describe`.
    instance_id: String,
    rows: Vec<Value>,
    submits: Vec<Value>,
    config_sets: Vec<Value>,
    resumed_via: Vec<String>,
    fail_submit: bool,
}

impl Backend {
    fn seeded(instance_id: &str) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            instance_id: instance_id.to_string(),
            rows: vec![
                json!({"id": 10, "role": "user", "content": "earlier", "timestamp": 1000.5}),
                json!({"id": 11, "role": "assistant", "content": "earlier reply", "timestamp": 1001.0}),
            ],
            ..Default::default()
        }))
    }

    fn push_row(&mut self, role: &str, content: &str) -> i64 {
        let id = self.rows.last().and_then(|r| r["id"].as_i64()).unwrap_or(0) + 1;
        self.rows.push(
            json!({"id": id, "role": role, "content": content, "timestamp": 2000.0 + id as f64}),
        );
        id
    }
}

async fn spawn_alias(label: &'static str, backend: Arc<Mutex<Backend>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let backend = Arc::clone(&backend);
            tokio::spawn(async move {
                let _ = serve(stream, label, backend).await;
            });
        }
    });
    addr
}

fn event(kind: &str, payload: Value) -> Message {
    let line = RpcNotification::new(
        "event",
        Some(json!({"type": kind, "session_id": "live-s1", "seq": 7, "payload": payload})),
    )
    .to_ndjson_line()
    .unwrap();
    Message::Text(line.into())
}

async fn serve(
    stream: TcpStream,
    label: &'static str,
    backend: Arc<Mutex<Backend>>,
) -> Result<(), String> {
    let mut peek = [0u8; 512];
    let n = stream.peek(&mut peek).await.map_err(|e| e.to_string())?;
    if !String::from_utf8_lossy(&peek[..n]).starts_with("GET /api/ws") {
        return serve_http(stream, backend).await;
    }
    let ws = accept_hdr_async(stream, |_: &Request, mut resp: Response| {
        resp.headers_mut().insert(
            "Sec-WebSocket-Protocol",
            HeaderValue::from_static(GATEWAY_SUBPROTOCOL),
        );
        Ok(resp)
    })
    .await
    .map_err(|e| e.to_string())?;
    let (mut sink, mut reader) = ws.split();
    let ready = RpcNotification::new(
        "event",
        Some(json!({"type": "gateway.ready", "payload": {"session_authority": true}})),
    )
    .to_ndjson_line()
    .unwrap();
    sink.send(Message::Text(ready.into()))
        .await
        .map_err(|e| e.to_string())?;

    while let Some(Ok(Message::Text(txt))) = reader.next().await {
        for frame in parse_ndjson_frames(&txt).map_err(|e| e.to_string())? {
            let IncomingFrame::ServerRequest(req) = frame else {
                continue;
            };
            let params = req.params.clone().unwrap_or_default();
            let mut st = backend.lock().await;
            let mut turn_events = Vec::new();
            let reply = match req.method.as_str() {
                "runtime.describe" if st.instance_id.is_empty() => {
                    RpcResponse::err(req.id, -32601, "unknown method: runtime.describe", None)
                }
                "runtime.describe" => RpcResponse::ok(
                    req.id,
                    json!({
                        "instance_id": st.instance_id, "profile_id": "default",
                        "authority_epoch": 1, "capabilities": ["session_authority_v1"],
                        "session_create": {"sources": ["gui"], "parameters": ["title"]},
                        "skin": null
                    }),
                ),
                "session.list" => RpcResponse::ok(
                    req.id,
                    json!({"sessions": [{"session_id": "s1", "id": "s1", "title": "Main",
                        "message_count": st.rows.len(), "running": false}]}),
                ),
                "session.resume" => {
                    st.resumed_via.push(label.to_string());
                    let messages: Vec<Value> = st
                        .rows
                        .iter()
                        .map(|r| {
                            json!({"role": r["role"], "text": r["content"],
                            "row_id": r["id"], "timestamp": r["timestamp"]})
                        })
                        .collect();
                    RpcResponse::ok(
                        req.id,
                        json!({"session_id": "live-s1", "stored_session_id": "s1",
                            "execution_generation": 1, "message_count": messages.len(),
                            "messages": messages}),
                    )
                }
                "config.set" => {
                    st.config_sets.push(params);
                    RpcResponse::ok(req.id, json!({"ok": true}))
                }
                "prompt.submit" => {
                    st.submits.push(params.clone());
                    if st.fail_submit {
                        RpcResponse::err(req.id, 4001, "invalid_params", None)
                    } else {
                        let text = params["text"].as_str().unwrap_or_default().to_string();
                        let user_row = st.push_row("user", &text);
                        let reply_text = format!("echo: {text}");
                        let assistant_row = st.push_row("assistant", &reply_text);
                        turn_events = vec![
                            event("message.start", json!({})),
                            event("message.delta", json!({"text": "echo: "})),
                            event(
                                "message.complete",
                                json!({"text": reply_text, "persisted_turn": {
                                    "row_ids": [user_row, assistant_row], "complete": true,
                                    "user_row_id": user_row,
                                    "final_assistant_row_id": assistant_row,
                                    "submission_id": params["submission_id"]}}),
                            ),
                        ];
                        RpcResponse::ok(
                            req.id,
                            json!({"admission_id": "adm-1",
                                "ref": {"profile_id": "default", "session_id": "s1"},
                                "sequence": 1, "status": "queued", "outcome": null,
                                "authority_epoch": 1, "execution_generation": 2}),
                        )
                    }
                }
                _ => RpcResponse::ok(req.id, json!({"ok": true})),
            };
            drop(st);
            sink.send(Message::Text(reply.to_ndjson_line().unwrap().into()))
                .await
                .map_err(|e| e.to_string())?;
            for ev in turn_events {
                sink.send(ev).await.map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

async fn serve_http(mut stream: TcpStream, backend: Arc<Mutex<Backend>>) -> Result<(), String> {
    let mut buf = vec![0u8; 8192];
    let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let (head, body) = req.split_once("\r\n\r\n").unwrap_or((&req, ""));
    let mut parts = head.lines().next().unwrap_or_default().split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    let path = path.split('?').next().unwrap_or_default();

    let reply = match (method, path) {
        ("GET", "/api/health") => json!({"ok": true, "version": "0.24.0", "auth_required": false}),
        ("POST", "/api/plugins/conduit_push/sessions/history-page") => {
            let ask: Value = serde_json::from_str(body).unwrap_or_default();
            let limit = ask["limit"].as_u64().unwrap_or(50) as usize;
            let offset = ask["offset"].as_u64().unwrap_or(0) as usize;
            let rows = backend.lock().await.rows.clone();
            let page: Vec<Value> = if ask["order"] == "latest" {
                let mut newest: Vec<Value> =
                    rows.into_iter().rev().skip(offset).take(limit).collect();
                newest.reverse();
                newest
            } else {
                rows.into_iter().skip(offset).take(limit).collect()
            };
            json!({"session_id": "s1", "messages": page})
        }
        _ => json!({"ok": true}),
    };
    let text = reply.to_string();
    let resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    stream
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}

fn new_engine() -> (Arc<HomiesEngine>, TempDir) {
    let dir = tempdir().unwrap();
    let key = MasterKey::generate();
    let store = LocalIndexStore::open_at(dir.path().join("index.sqlite3"), key.clone()).unwrap();
    let keystore: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
    (
        Arc::new(HomiesEngine::new(keystore, store, key).unwrap()),
        dir,
    )
}

async fn register(engine: &Arc<HomiesEngine>, id: &str, addr: SocketAddr) {
    engine
        .dispatch(CoreCommand::RegisterGateway {
            endpoint: AgentEndpoint::new(id, id, format!("http://{addr}"))
                .with_auth_mode(GatewayAuthMode::Token),
            secret: "tok".into(),
            cf_access_client_secret: None,
        })
        .await
        .unwrap();
}

fn send(conversation_id: &str, text: &str, model: Option<&str>) -> CoreCommand {
    CoreCommand::SendMessage {
        conversation_id: conversation_id.to_string(),
        text: text.to_string(),
        thread_id: None,
        model: model.map(str::to_string),
        intent_id: None,
        reasoning_effort: None,
        attachments: Vec::new(),
    }
}

fn direct_ids(snap: &AppStateSnapshot) -> Vec<String> {
    snap.conversations
        .iter()
        .filter(|c| c.id.starts_with("dm:"))
        .map(|c| c.id.clone())
        .collect()
}

fn ids(messages: &[UnifiedMessage]) -> Vec<&str> {
    messages.iter().map(|m| m.id.as_str()).collect()
}

/// Wait until the open chat's messages satisfy `done` (live events arrive asynchronously).
async fn wait_for_messages(
    engine: &Arc<HomiesEngine>,
    done: impl Fn(&[UnifiedMessage]) -> bool,
) -> Vec<UnifiedMessage> {
    for _ in 0..100 {
        let messages = engine.snapshot().await.open_messages;
        if done(&messages) {
            return messages;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!(
        "open chat never reached the expected state: {:?}",
        ids(&engine.snapshot().await.open_messages)
    );
}

#[tokio::test]
async fn aliases_share_one_chat_and_messages_stay_unique_and_ordered() {
    let backend = Backend::seeded("inst-1");
    let (engine, _dir) = new_engine();
    register(
        &engine,
        "local",
        spawn_alias("local", Arc::clone(&backend)).await,
    )
    .await;
    register(
        &engine,
        "yumeko",
        spawn_alias("yumeko", Arc::clone(&backend)).await,
    )
    .await;

    // Two aliases of one backend: one chat, keyed by the instance, both views carry the id.
    let snap = engine.snapshot().await;
    assert_eq!(direct_ids(&snap), ["dm:inst-1:s1"]);
    assert!(snap
        .gateways
        .iter()
        .all(|g| g.instance_id.as_deref() == Some("inst-1")));
    assert_eq!(snap.conversations[0].gateway_id, "local");
    assert_eq!(engine.canonical_gateway_id("yumeko").await, "local");

    // An alias-keyed id the UI may still hold opens the canonical chat with real row ids.
    engine
        .dispatch(CoreCommand::OpenConversation {
            conversation_id: "dm:yumeko:s1".into(),
        })
        .await
        .unwrap();
    let snap = engine.snapshot().await;
    assert_eq!(snap.open_conversation_id.as_deref(), Some("dm:inst-1:s1"));
    assert_eq!(ids(&snap.open_messages), ["row:10", "row:11"]);
    assert_eq!(snap.open_messages[0].timestamp, 1000);

    // Send: one submission id, canonical params only, model applied through config.set.
    engine
        .dispatch(send("dm:inst-1:s1", "hello", Some("model-b")))
        .await
        .unwrap();
    let messages = wait_for_messages(&engine, |m| {
        ids(m) == ["row:10", "row:11", "row:12", "row:13"]
    })
    .await;
    assert_eq!(messages[2].text, "hello");
    assert_eq!(messages[3].text, "echo: hello");
    let sent = &messages[2];
    assert!(matches!(
        sent.delivery_status.as_deref(),
        Some("sent" | "delivered")
    ));
    assert_eq!(sent.admission_id.as_deref(), Some("adm-1"));
    {
        let st = backend.lock().await;
        assert_eq!(st.submits.len(), 1);
        let params = st.submits[0].as_object().unwrap();
        assert_eq!(params["session_id"], "live-s1");
        assert_eq!(params["surface"], "desktop");
        assert_eq!(params["submission_id"], params["input_id"]);
        assert_eq!(
            sent.submission_id.as_deref(),
            params["submission_id"].as_str()
        );
        let mut keys: Vec<&str> = params.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["input_id", "session_id", "submission_id", "surface", "text"]
        );
        assert_eq!(st.config_sets.len(), 1);
        assert_eq!(st.config_sets[0]["key"], "model");
        assert_eq!(st.config_sets[0]["value"], "model-b");
        // All session I/O went through the canonical alias.
        assert!(st.resumed_via.iter().all(|alias| alias == "local"));
    }

    // Reopening merges the same transcript again: nothing duplicates or reorders.
    engine
        .dispatch(CoreCommand::OpenConversation {
            conversation_id: "dm:inst-1:s1".into(),
        })
        .await
        .unwrap();
    let reopened = engine.snapshot().await.open_messages;
    assert_eq!(ids(&reopened), ["row:10", "row:11", "row:12", "row:13"]);
    assert_eq!(reopened[2].delivery_status.as_deref(), Some("delivered"));

    // A prompt sent from Conduit shows up in the open chat without reopening it.
    {
        let mut st = backend.lock().await;
        st.push_row("user", "sent from conduit");
        st.push_row("assistant", "reply to conduit");
    }
    // Refresh requests coalesce, so the result may land just after the call returns.
    engine.refresh_open_direct_if_needed().await.unwrap();
    engine.refresh_open_direct_if_needed().await.unwrap();
    let refreshed = wait_for_messages(&engine, |m| {
        ids(m) == ["row:10", "row:11", "row:12", "row:13", "row:14", "row:15"]
    })
    .await;
    assert_eq!(refreshed[4].text, "sent from conduit");
    assert_eq!(direct_ids(&engine.snapshot().await), ["dm:inst-1:s1"]);
}

#[tokio::test]
async fn failed_send_stays_visible_and_marked_failed() {
    let backend = Backend::seeded("inst-1");
    backend.lock().await.fail_submit = true;
    let (engine, _dir) = new_engine();
    register(
        &engine,
        "local",
        spawn_alias("local", Arc::clone(&backend)).await,
    )
    .await;
    engine
        .dispatch(CoreCommand::OpenConversation {
            conversation_id: "dm:inst-1:s1".into(),
        })
        .await
        .unwrap();

    let err = engine
        .dispatch(send("dm:inst-1:s1", "will not land", None))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("4001"), "{err}");

    let snap = engine.snapshot().await;
    let failed = snap.open_messages.last().unwrap();
    assert_eq!(failed.text, "will not land");
    assert_eq!(failed.delivery_status.as_deref(), Some("failed"));
    assert!(failed.id.starts_with("client:"));
    assert_eq!(snap.open_messages.len(), 3);
    assert!(!snap.conversations[0].working);

    // History reloads keep the failed message where the user can see it.
    engine.refresh_open_direct_if_needed().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let after = engine.snapshot().await.open_messages;
    assert_eq!(after.len(), 3);
    assert_eq!(after[2].delivery_status.as_deref(), Some("failed"));
}

#[tokio::test]
async fn gateway_without_runtime_describe_keeps_its_own_key() {
    let backend = Backend::seeded("");
    let (engine, _dir) = new_engine();
    register(
        &engine,
        "legacy",
        spawn_alias("legacy", Arc::clone(&backend)).await,
    )
    .await;

    let snap = engine.snapshot().await;
    assert_eq!(direct_ids(&snap), ["dm:legacy:s1"]);
    assert!(snap.gateways[0].instance_id.is_none());
    assert!(snap.gateways[0].connected);
    assert_eq!(engine.canonical_gateway_id("legacy").await, "legacy");
}

#[tokio::test]
async fn attachments_are_cached_passed_by_path_and_readable_as_data_urls() {
    let backend = Backend::seeded("inst-1");
    let (engine, dir) = new_engine();
    register(
        &engine,
        "local",
        spawn_alias("local", Arc::clone(&backend)).await,
    )
    .await;

    engine
        .dispatch(CoreCommand::SendMessage {
            conversation_id: "dm:inst-1:s1".into(),
            text: "see image".into(),
            thread_id: None,
            model: None,
            intent_id: None,
            reasoning_effort: None,
            attachments: vec![AttachmentInput {
                name: "shot 1.png".into(),
                mime: "image/png".into(),
                data_base64: BASE64.encode(PNG),
            }],
        })
        .await
        .unwrap();

    let sent = backend.lock().await.submits[0]["attachments"].clone();
    assert_eq!(sent.as_array().unwrap().len(), 1);
    assert_eq!(sent[0]["mime"], "image/png");
    let path = sent[0]["path"].as_str().unwrap().to_string();
    assert!(Path::new(&path).starts_with(dir.path().join("media-cache")));
    assert!(path.ends_with("-shot_1.png"));
    assert_eq!(std::fs::read(&path).unwrap(), PNG);

    let event = engine
        .dispatch(CoreCommand::ReadAttachment { path: path.clone() })
        .await
        .unwrap();
    let CoreEvent::AttachmentRead {
        path: echoed,
        mime,
        data_url,
    } = event
    else {
        panic!("expected AttachmentRead");
    };
    assert_eq!(echoed, path);
    assert_eq!(mime, "image/png");
    assert_eq!(
        data_url,
        format!("data:image/png;base64,{}", BASE64.encode(PNG))
    );

    // The index database sits next to the cache and must never be readable this way.
    let index = dir.path().join("index.sqlite3");
    assert!(engine
        .dispatch(CoreCommand::ReadAttachment {
            path: index.to_string_lossy().into_owned(),
        })
        .await
        .is_err());

    // Traversal in the name is refused before anything is written or submitted.
    let refused = engine
        .dispatch(CoreCommand::SendMessage {
            conversation_id: "dm:inst-1:s1".into(),
            text: "nope".into(),
            thread_id: None,
            model: None,
            intent_id: None,
            reasoning_effort: None,
            attachments: vec![AttachmentInput {
                name: "../../escape.png".into(),
                mime: "image/png".into(),
                data_base64: BASE64.encode(PNG),
            }],
        })
        .await;
    assert!(refused.is_err());
    assert_eq!(backend.lock().await.submits.len(), 1);
}
