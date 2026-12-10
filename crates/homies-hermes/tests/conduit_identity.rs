//! Loopback HTTP fixture tests for Conduit `/memory/context` and `/personality` helpers.

use std::net::SocketAddr;
use std::sync::Arc;

use homies_hermes::{
    parse_memory_context_blocks, AgentEndpoint, GatewayAuthMode, GatewayCredentials,
    GatewayHttpClient, HermesError,
};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

#[derive(Default)]
struct MockHttpState {
    requests: Mutex<Vec<String>>,
    memory_404: bool,
}

async fn spawn_http_server(state: Arc<MockHttpState>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let _ = handle_http(stream, st).await;
            });
        }
    });
    addr
}

async fn handle_http(mut stream: TcpStream, state: Arc<MockHttpState>) -> Result<(), String> {
    let mut buf = vec![0u8; 4096];
    let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let target = req
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or_default()
        .to_string();
    state.requests.lock().await.push(target.clone());

    let rule = "═".repeat(46);
    let (status, body) = if target.starts_with("/api/plugins/conduit_push/memory/context") {
        if state.memory_404 {
            ("404 Not Found", json!({"error": "not found"}).to_string())
        } else {
            let rendered = format!(
                "Honcho external provider preamble\nUnframed summary.\n\n\
                 {rule}\nMEMORY (your personal notes) [24% - 520/2,200 chars]\n{rule}\n\
                 - Keep modules compact.\n\n\
                 {rule}\nUSER PROFILE (who the user is) [11% - 150/1,375 chars]\n{rule}\n\
                 - Prefers offline tests.\n"
            );
            (
                "200 OK",
                json!({
                    "ok": true,
                    "available": true,
                    "context": rendered,
                    "provider": "honcho+builtin",
                    "recall": {"enabled": true}
                })
                .to_string(),
            )
        }
    } else if target.starts_with("/api/plugins/conduit_push/personality") {
        (
            "200 OK",
            json!({
                "ok": true,
                "available": true,
                "text": "Direct systems engineer."
            })
            .to_string(),
        )
    } else {
        ("404 Not Found", json!({"error": "unknown"}).to_string())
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

#[tokio::test]
async fn conduit_memory_context_and_personality_helpers_decode_real_payloads() {
    let state = Arc::new(MockHttpState::default());
    let addr = spawn_http_server(Arc::clone(&state)).await;
    let endpoint = AgentEndpoint::new("m1n1", "m1n1", format!("http://{addr}"))
        .with_auth_mode(GatewayAuthMode::Token);
    let client = GatewayHttpClient::new(endpoint, GatewayCredentials::default()).unwrap();

    let mem = client.get_memory_context(Some("research")).await.unwrap();
    assert!(mem.ok);
    assert!(mem.available);
    assert_eq!(mem.provider.as_deref(), Some("honcho+builtin"));
    let blocks = parse_memory_context_blocks(mem.context.as_deref().unwrap());
    assert_eq!(blocks.memory.as_deref(), Some("- Keep modules compact."));
    assert_eq!(
        blocks.user_profile.as_deref(),
        Some("- Prefers offline tests.")
    );

    let pers = client.get_personality(Some("research")).await.unwrap();
    assert!(pers.ok);
    assert!(pers.available);
    assert_eq!(pers.text.as_deref(), Some("Direct systems engineer."));

    let seen = state.requests.lock().await.clone();
    assert_eq!(
        seen,
        vec![
            "/api/plugins/conduit_push/memory/context?profile=research",
            "/api/plugins/conduit_push/personality?profile=research",
        ]
    );
}

#[tokio::test]
async fn conduit_memory_context_surfaces_404_as_http_status_error() {
    let state = Arc::new(MockHttpState {
        memory_404: true,
        ..Default::default()
    });
    let addr = spawn_http_server(state).await;
    let endpoint = AgentEndpoint::new("m1n1", "m1n1", format!("http://{addr}"))
        .with_auth_mode(GatewayAuthMode::Token);
    let client = GatewayHttpClient::new(endpoint, GatewayCredentials::default()).unwrap();

    let err = client
        .get_memory_context(Some("default"))
        .await
        .unwrap_err();
    assert!(matches!(err, HermesError::HttpStatus { status: 404, .. }));
}
