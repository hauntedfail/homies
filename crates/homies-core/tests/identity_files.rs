//! End-to-end offline integration tests for `HomiesEngine` identity file reads/writes,
//! Conduit `/memory/context` + `/personality` fallbacks, and avatar-only persona updates.

use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use homies_core::homies_hermes::{
    parse_ndjson_frames, AgentEndpoint, GatewayAuthMode, IncomingFrame, RpcNotification,
    RpcRequest, RpcResponse, GATEWAY_SUBPROTOCOL,
};
use homies_core::homies_security::{KeyStore, MasterKey, MemoryKeyStore};
use homies_core::{CoreCommand, CoreError, HomiesEngine, IdentityFileKind, LocalIndexStore};
use serde_json::{json, Value};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::http::header::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

#[derive(Default)]
struct MockIdentityGateway {
    soul_text: Mutex<String>,
    soul_updated_at: Mutex<Option<String>>,
    describe_fails: bool,
    memory_available: bool,
    memory_404: bool,
    personality_text: Option<String>,
    rpc_calls: Mutex<Vec<(String, Value)>>,
}

async fn spawn_mock_gateway(state: Arc<MockIdentityGateway>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let _ = route_connection(stream, st).await;
            });
        }
    });
    addr
}

async fn route_connection(
    stream: TcpStream,
    state: Arc<MockIdentityGateway>,
) -> Result<(), String> {
    let mut peek = [0u8; 512];
    let n = stream.peek(&mut peek).await.map_err(|e| e.to_string())?;
    let head = String::from_utf8_lossy(&peek[..n]);
    if head.starts_with("GET /api/ws") {
        handle_ws(stream, state).await
    } else {
        handle_http(stream, state).await
    }
}

async fn handle_http(mut stream: TcpStream, state: Arc<MockIdentityGateway>) -> Result<(), String> {
    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let target = req
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or_default();

    let rule = "═".repeat(46);
    let (status, body) = if target.starts_with("/api/health") {
        (
            "200 OK",
            json!({"ok": true, "version": "0.24.0", "auth_required": false}).to_string(),
        )
    } else if target.starts_with("/api/auth/me") {
        (
            "200 OK",
            json!({"user_id": "operator", "display_name": "Operator"}).to_string(),
        )
    } else if target.starts_with("/api/plugins/conduit_push/capabilities") {
        (
            "200 OK",
            json!({"ok": true, "capabilities": ["memory", "personality"]}).to_string(),
        )
    } else if target.starts_with("/api/plugins/conduit_push/memory/context") {
        if state.memory_404 {
            ("404 Not Found", json!({"error": "missing"}).to_string())
        } else if !state.memory_available {
            (
                "200 OK",
                json!({"ok": true, "available": false, "context": null}).to_string(),
            )
        } else {
            let rendered = format!(
                "External provider preamble to ignore.\n\n\
                 {rule}\nMEMORY (your personal notes) [20%]\n{rule}\n\
                 Remember the offline verification gates.\n\n\
                 {rule}\nUSER PROFILE (who the user is) [10%]\n{rule}\n\
                 macOS desktop operator.\n"
            );
            (
                "200 OK",
                json!({
                    "ok": true,
                    "available": true,
                    "context": rendered,
                    "provider": "builtin",
                    "recall": null
                })
                .to_string(),
            )
        }
    } else if target.starts_with("/api/plugins/conduit_push/personality") {
        match &state.personality_text {
            Some(text) => (
                "200 OK",
                json!({"ok": true, "available": true, "text": text}).to_string(),
            ),
            None => (
                "200 OK",
                json!({"ok": true, "available": false, "text": null}).to_string(),
            ),
        }
    } else {
        ("404 Not Found", json!({"ok": false}).to_string())
    };

    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}

async fn handle_ws(stream: TcpStream, state: Arc<MockIdentityGateway>) -> Result<(), String> {
    let ws = accept_hdr_async(stream, |_req: &Request, mut resp: Response| {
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
        "gateway.ready",
        Some(json!({
            "protocol": GATEWAY_SUBPROTOCOL,
            "server_version": "0.24.0",
            "profile": "alpha"
        })),
    )
    .to_ndjson_line()
    .unwrap();
    sink.send(Message::Text(ready.into()))
        .await
        .map_err(|e| e.to_string())?;

    while let Some(Ok(Message::Text(text))) = reader.next().await {
        for frame in parse_ndjson_frames(&text).map_err(|e| e.to_string())? {
            if let IncomingFrame::ServerRequest(req) = frame {
                handle_rpc(req, &state, &mut sink).await?;
            }
        }
    }
    Ok(())
}

async fn handle_rpc<S>(
    req: RpcRequest,
    state: &MockIdentityGateway,
    sink: &mut S,
) -> Result<(), String>
where
    S: SinkExt<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let params = req.params.clone().unwrap_or(Value::Null);
    state
        .rpc_calls
        .lock()
        .await
        .push((req.method.clone(), params.clone()));

    let line = match req.method.as_str() {
        "profiles.list" => {
            let soul = state.soul_text.lock().await.clone();
            RpcResponse::ok(
                req.id,
                json!({
                    "profiles": [{
                        "name": "alpha",
                        "display_name": "Alpha",
                        "active": true,
                        "description": "Primary node",
                        "soul": soul
                    }]
                }),
            )
            .to_ndjson_line()
            .unwrap()
        }
        "profiles.describe" => {
            if state.describe_fails {
                RpcResponse::err(req.id, -32601, "profiles.describe unavailable", None)
                    .to_ndjson_line()
                    .unwrap()
            } else {
                let soul = state.soul_text.lock().await.clone();
                let soul_ts = state.soul_updated_at.lock().await.clone();
                let mut profile = json!({
                    "name": "alpha",
                    "soul": soul,
                    "updated_at": "2099-01-01T00:00:00Z"
                });
                if let Some(ts) = soul_ts {
                    profile["soul_updated_at"] = Value::String(ts);
                }
                RpcResponse::ok(req.id, profile).to_ndjson_line().unwrap()
            }
        }
        "profiles.configure" => {
            if let Some(soul) = params.get("soul").and_then(Value::as_str) {
                *state.soul_text.lock().await = soul.to_string();
                *state.soul_updated_at.lock().await = Some("2026-10-12T15:00:00Z".to_string());
            }
            let ts = state.soul_updated_at.lock().await.clone();
            RpcResponse::ok(
                req.id,
                json!({
                    "ok": true,
                    "applied": {"soul": true},
                    "profile": {
                        "name": "alpha",
                        "soul_updated_at": ts
                    }
                }),
            )
            .to_ndjson_line()
            .unwrap()
        }
        "profiles.set_asset" => RpcResponse::ok(req.id, json!({"ok": true}))
            .to_ndjson_line()
            .unwrap(),
        "session.list" => RpcResponse::ok(req.id, json!({"sessions": []}))
            .to_ndjson_line()
            .unwrap(),
        "subagent.list" => RpcResponse::ok(req.id, json!({"subagents": []}))
            .to_ndjson_line()
            .unwrap(),
        "model.options" => RpcResponse::ok(req.id, json!({"providers": []}))
            .to_ndjson_line()
            .unwrap(),
        _ => RpcResponse::err(req.id, -32601, "method not found", None)
            .to_ndjson_line()
            .unwrap(),
    };

    sink.send(Message::Text(line.into()))
        .await
        .map_err(|e| e.to_string())
}

async fn setup_engine_with_gateway(
    state: Arc<MockIdentityGateway>,
) -> (TempDir, Arc<HomiesEngine>) {
    let addr = spawn_mock_gateway(state).await;
    let temp = TempDir::new().unwrap();
    let master_key = MasterKey::from_bytes([7u8; 32]);
    let keystore: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
    let db_path = temp.path().join("index.db");
    let store = LocalIndexStore::open_at(&db_path, master_key.clone()).unwrap();
    let engine = Arc::new(HomiesEngine::new(keystore, store, master_key).unwrap());

    let endpoint = AgentEndpoint::new("gw-alpha", "Alpha Gateway", format!("http://{addr}"))
        .with_auth_mode(GatewayAuthMode::Token);
    engine
        .dispatch(CoreCommand::RegisterGateway {
            endpoint,
            secret: String::new(),
            cf_access_client_secret: None,
        })
        .await
        .unwrap();
    (temp, engine)
}

#[tokio::test]
async fn engine_reads_and_writes_identity_files_with_file_specific_dates_and_readonly_snapshots() {
    let state = Arc::new(MockIdentityGateway {
        soul_text: Mutex::new("Initial soul text.".to_string()),
        soul_updated_at: Mutex::new(None),
        describe_fails: false,
        memory_available: true,
        memory_404: false,
        personality_text: None,
        rpc_calls: Mutex::new(Vec::new()),
    });
    let (_tmp, engine) = setup_engine_with_gateway(Arc::clone(&state)).await;

    // Generic profile updated_at must NOT leak into SOUL.md updated_at.
    let soul = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::Soul)
        .await
        .unwrap();
    assert!(soul.available);
    assert!(soul.writable);
    assert_eq!(soul.content.as_deref(), Some("Initial soul text."));
    assert_eq!(soul.updated_at, None);

    // Writing SOUL.md uses profiles.configure and returns server's file-specific timestamp.
    let written = engine
        .write_identity_file("gw-alpha", "alpha", IdentityFileKind::Soul, "Updated soul.")
        .await
        .unwrap();
    assert!(written.ok);
    assert_eq!(written.content, "Updated soul.");
    assert_eq!(written.updated_at.as_deref(), Some("2026-10-12T15:00:00Z"));

    // MEMORY.md and USER.md parse builtin 46-rule blocks as read-only snapshots.
    let mem = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::Memory)
        .await
        .unwrap();
    assert!(mem.available);
    assert!(!mem.writable);
    assert_eq!(
        mem.content.as_deref(),
        Some("Remember the offline verification gates.")
    );
    assert_eq!(mem.updated_at, None);

    let user = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::User)
        .await
        .unwrap();
    assert!(user.available);
    assert!(!user.writable);
    assert_eq!(user.content.as_deref(), Some("macOS desktop operator."));

    // IDENTITY.md is explicitly unavailable on the current backend.
    let identity = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::Identity)
        .await
        .unwrap();
    assert!(!identity.available);
    assert!(!identity.writable);

    // Read-only / unavailable writes are rejected cleanly.
    let err_mem = engine
        .write_identity_file("gw-alpha", "alpha", IdentityFileKind::Memory, "nope")
        .await
        .unwrap_err();
    assert!(matches!(err_mem, CoreError::InvalidCommand(_)));
    let err_id = engine
        .write_identity_file("gw-alpha", "alpha", IdentityFileKind::Identity, "nope")
        .await
        .unwrap_err();
    assert!(matches!(err_id, CoreError::InvalidCommand(_)));

    // Avatar-only persona update invokes profiles.set_asset without an empty profiles.configure.
    state.rpc_calls.lock().await.clear();
    engine
        .dispatch(CoreCommand::UpdateProfilePersona {
            gateway_id: "gw-alpha".to_string(),
            profile: "alpha".to_string(),
            display_name: None,
            description: None,
            soul: None,
            title: None,
            avatar_data_url: None,
            clear_avatar: true,
        })
        .await
        .unwrap();
    let calls = state.rpc_calls.lock().await.clone();
    assert!(calls.iter().any(|(m, _)| m == "profiles.set_asset"));
    assert!(!calls.iter().any(|(m, _)| m == "profiles.configure"));
}

#[tokio::test]
async fn soul_falls_back_to_readonly_personality_and_missing_memory_resolves_unavailable() {
    let state = Arc::new(MockIdentityGateway {
        soul_text: Mutex::new(String::new()),
        soul_updated_at: Mutex::new(None),
        describe_fails: true,
        memory_available: false,
        memory_404: true,
        personality_text: Some("Read-only personality fallback.".to_string()),
        rpc_calls: Mutex::new(Vec::new()),
    });
    let (_tmp, engine) = setup_engine_with_gateway(state).await;

    let soul = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::Soul)
        .await
        .unwrap();
    assert!(soul.available);
    assert!(!soul.writable);
    assert_eq!(
        soul.content.as_deref(),
        Some("Read-only personality fallback.")
    );
    assert_eq!(soul.updated_at, None);

    let mem = engine
        .read_identity_file("gw-alpha", "alpha", IdentityFileKind::Memory)
        .await
        .unwrap();
    assert!(!mem.available);
    assert!(!mem.writable);
}
