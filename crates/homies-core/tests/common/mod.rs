//! Pure-Tokio real loopback mock HTTP + RFC 6455 WebSocket Hermes Gateway server for offline tests.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use homies_hermes::{
    parse_ndjson_frames, IncomingFrame, RpcId, RpcNotification, RpcRequest, RpcResponse,
    GATEWAY_SUBPROTOCOL, GATEWAY_TICKET_SUBPROTOCOL_PREFIX, SESSION_TOKEN_HEADER,
};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex};

pub const TEST_SESSION_TOKEN: &str = "homies-core-mock-token";
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

pub struct MockHermesState {
    pub minted_tickets: Mutex<HashSet<String>>,
    pub ticket_seq: AtomicUsize,
    pub prompt_replies: Mutex<HashMap<String, Value>>,
    pub received_steers: Mutex<Vec<(String, String)>>,
    pub force_close_tx: watch::Sender<bool>,
}

impl Default for MockHermesState {
    fn default() -> Self {
        let (force_close_tx, _) = watch::channel(false);
        Self {
            minted_tickets: Mutex::new(HashSet::new()),
            ticket_seq: AtomicUsize::new(0),
            prompt_replies: Mutex::new(HashMap::new()),
            received_steers: Mutex::new(Vec::new()),
            force_close_tx,
        }
    }
}

pub async fn spawn_mock_hermes(state: Arc<MockHermesState>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let _ = handle_conn(stream, st).await;
            });
        }
    });
    addr
}

async fn handle_conn(mut stream: TcpStream, state: Arc<MockHermesState>) -> Result<(), String> {
    let req_bytes = read_http_headers(&mut stream).await?;
    let req_text = String::from_utf8_lossy(&req_bytes);
    let mut lines = req_text.split("\r\n");
    let first_line = lines.next().unwrap_or_default();
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();

    let mut headers = HashMap::<String, String>::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    if method == "POST" && path.starts_with("/api/webapp/socket-ticket") {
        let tok = headers.get(&SESSION_TOKEN_HEADER.to_ascii_lowercase());
        let (status, body) = if tok.map(String::as_str) == Some(TEST_SESSION_TOKEN) {
            let seq = state.ticket_seq.fetch_add(1, Ordering::SeqCst) + 1;
            let ticket = format!("core-tkt-{seq}");
            state.minted_tickets.lock().await.insert(ticket.clone());
            (
                "HTTP/1.1 200 OK",
                json!({ "ticket": ticket, "expires_in": 60 }).to_string(),
            )
        } else {
            (
                "HTTP/1.1 401 Unauthorized",
                json!({ "error": "unauthorized" }).to_string(),
            )
        };
        let resp = format!(
            "{status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        stream
            .write_all(resp.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        return Ok(());
    }

    if method == "GET" && path.starts_with("/api/ws") {
        let ws_key = headers
            .get("sec-websocket-key")
            .cloned()
            .ok_or_else(|| "missing Sec-WebSocket-Key".to_string())?;
        let proto_hdr = headers
            .get("sec-websocket-protocol")
            .cloned()
            .unwrap_or_default();
        let protos: Vec<&str> = proto_hdr.split(',').map(str::trim).collect();
        let has_proto = protos.contains(&GATEWAY_SUBPROTOCOL);
        let ticket = protos
            .iter()
            .find_map(|p| p.strip_prefix(GATEWAY_TICKET_SUBPROTOCOL_PREFIX));

        let ticket_ok = match ticket {
            Some(t) => state.minted_tickets.lock().await.remove(t),
            None => false,
        };
        if !has_proto || !ticket_ok {
            let resp = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes()).await;
            return Ok(());
        }

        let accept = compute_ws_accept(&ws_key);
        let upgrade = format!(
            "HTTP/1.1 101 Switching Protocols\r\n\
             Upgrade: websocket\r\n\
             Connection: Upgrade\r\n\
             Sec-WebSocket-Accept: {accept}\r\n\
             Sec-WebSocket-Protocol: {GATEWAY_SUBPROTOCOL}\r\n\r\n"
        );
        stream
            .write_all(upgrade.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        return run_ws_session(stream, state).await;
    }

    let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let _ = stream.write_all(resp.as_bytes()).await;
    Ok(())
}

async fn run_ws_session(mut stream: TcpStream, state: Arc<MockHermesState>) -> Result<(), String> {
    let ready = RpcNotification::new(
        "gateway.ready",
        Some(json!({
            "protocol": GATEWAY_SUBPROTOCOL,
            "server_version": "0.9.0-test",
            "profile": "default",
            "session_id": "sess-core-1"
        })),
    )
    .to_ndjson_line()
    .map_err(|e| e.to_string())?;
    write_ws_frame(&mut stream, 0x1, ready.as_bytes()).await?;

    let mut close_rx = state.force_close_tx.subscribe();

    loop {
        let frame_opt = tokio::select! {
            changed = close_rx.changed() => {
                if changed.is_ok() && *close_rx.borrow() {
                    let _ = write_ws_frame(&mut stream, 0x8, &[]).await;
                    return Ok(());
                }
                continue;
            }
            frame = read_ws_frame(&mut stream) => frame?,
        };

        let Some((opcode, payload)) = frame_opt else {
            return Ok(());
        };

        match opcode {
            0x8 => {
                let _ = write_ws_frame(&mut stream, 0x8, &[]).await;
                return Ok(());
            }
            0x9 => {
                write_ws_frame(&mut stream, 0xA, &payload).await?;
            }
            0x1 => {
                let text = String::from_utf8_lossy(&payload);
                let frames = parse_ndjson_frames(&text).map_err(|e| e.to_string())?;
                for frame in frames {
                    handle_rpc_frame(&mut stream, &state, frame).await?;
                }
            }
            _ => {}
        }
    }
}

async fn handle_rpc_frame(
    stream: &mut TcpStream,
    state: &Arc<MockHermesState>,
    frame: IncomingFrame,
) -> Result<(), String> {
    match frame {
        IncomingFrame::Notification(_) => Ok(()),
        IncomingFrame::Response(resp) => {
            if let Some(res) = resp.result {
                let req_id = resp.id.to_key();
                state
                    .prompt_replies
                    .lock()
                    .await
                    .insert(req_id.clone(), res);
                if req_id == "srq-1" {
                    send_notif(
                        stream,
                        "message.delta",
                        json!({
                            "run_id": "run-42",
                            "session_id": "sess-core-1",
                            "text": "Approved and executed cleanly."
                        }),
                    )
                    .await?;
                    send_notif(
                        stream,
                        "run.status",
                        json!({
                            "run_id": "run-42",
                            "status": "completed"
                        }),
                    )
                    .await?;
                }
            }
            Ok(())
        }
        IncomingFrame::ServerRequest(req) => {
            let params = req.params.clone().unwrap_or(Value::Null);
            match req.method.as_str() {
                "message.send" => {
                    send_ok(stream, req.id, json!({ "run_id": "run-42", "accepted": true })).await?;
                    send_notif(
                        stream,
                        "thinking.delta",
                        json!({
                            "run_id": "run-42",
                            "session_id": "sess-core-1",
                            "text": "Inspecting workspace before executing tool."
                        }),
                    )
                    .await?;
                    send_notif(
                        stream,
                        "tool.call",
                        json!({
                            "run_id": "run-42",
                            "call_id": "call-1",
                            "name": "terminal",
                            "arguments": { "cmd": "cargo check" }
                        }),
                    )
                    .await?;
                    send_notif(
                        stream,
                        "tool.result",
                        json!({
                            "run_id": "run-42",
                            "call_id": "call-1",
                            "name": "terminal",
                            "output": { "exit_code": 0 },
                            "is_error": false
                        }),
                    )
                    .await?;
                    let srq = RpcRequest::new(
                        RpcId::String("srq-1".to_string()),
                        "approval.request",
                        Some(json!({
                            "kind": "approval",
                            "prompt": "Allow deployment step?",
                            "options": ["approve", "deny"]
                        })),
                    )
                    .to_ndjson_line()
                    .map_err(|e| e.to_string())?;
                    write_ws_frame(stream, 0x1, srq.as_bytes()).await?;
                }
                "profiles.list" => {
                    send_ok(
                        stream,
                        req.id,
                        json!({
                            "profiles": [
                                { "name": "default", "display_name": "Default", "active": true, "model": "hermes-4" }
                            ]
                        }),
                    )
                    .await?;
                }
                "session.transcript" => {
                    send_ok(
                        stream,
                        req.id,
                        json!({
                            "items": [
                                { "role": "user", "text": "status check" },
                                { "role": "assistant", "text": "all green" }
                            ],
                            "next_cursor": "cur-2",
                            "has_more": true
                        }),
                    )
                    .await?;
                }
                "subagent.list" => {
                    send_ok(
                        stream,
                        req.id,
                        json!({
                            "subagents": [
                                { "id": "sub-1", "role": "researcher", "status": "running", "session_id": "sess-sub-1" }
                            ]
                        }),
                    )
                    .await?;
                }
                "subagent.tail" => {
                    send_ok(
                        stream,
                        req.id,
                        json!({ "subagent_id": params["subagent_id"], "lines": ["scanning crates"] }),
                    )
                    .await?;
                }
                "subagent.steer" => {
                    let sid = params["subagent_id"].as_str().unwrap_or_default().to_string();
                    let msg = params["message"].as_str().unwrap_or_default().to_string();
                    state.received_steers.lock().await.push((sid.clone(), msg));
                    send_ok(stream, req.id, json!({ "steered": true, "subagent_id": sid })).await?;
                }
                "subagent.interrupt" => {
                    send_ok(
                        stream,
                        req.id,
                        json!({ "interrupted": true, "subagent_id": params["subagent_id"] }),
                    )
                    .await?;
                }
                _ => {
                    send_ok(stream, req.id, json!({ "ok": true })).await?;
                }
            }
            Ok(())
        }
    }
}

async fn send_ok(stream: &mut TcpStream, id: RpcId, result: Value) -> Result<(), String> {
    let line = RpcResponse::ok(id, result)
        .to_ndjson_line()
        .map_err(|e| e.to_string())?;
    write_ws_frame(stream, 0x1, line.as_bytes()).await
}

async fn send_notif(stream: &mut TcpStream, method: &str, params: Value) -> Result<(), String> {
    let line = RpcNotification::new(method, Some(params))
        .to_ndjson_line()
        .map_err(|e| e.to_string())?;
    write_ws_frame(stream, 0x1, line.as_bytes()).await
}

async fn read_http_headers(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while buf.len() < 16_384 {
        let n = stream.read(&mut byte).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        buf.push(byte[0]);
        if buf.ends_with(b"\r\n\r\n") {
            return Ok(buf);
        }
    }
    Err("incomplete HTTP headers".to_string())
}

async fn read_ws_frame(stream: &mut TcpStream) -> Result<Option<(u8, Vec<u8>)>, String> {
    let mut head = [0u8; 2];
    if let Err(err) = stream.read_exact(&mut head).await {
        if err.kind() == std::io::ErrorKind::UnexpectedEof {
            return Ok(None);
        }
        return Err(err.to_string());
    }
    let opcode = head[0] & 0x0F;
    let masked = (head[1] & 0x80) != 0;
    let mut len = (head[1] & 0x7F) as u64;
    if len == 126 {
        let mut ext = [0u8; 2];
        stream.read_exact(&mut ext).await.map_err(|e| e.to_string())?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        stream.read_exact(&mut ext).await.map_err(|e| e.to_string())?;
        len = u64::from_be_bytes(ext);
    }

    let mask_key = if masked {
        let mut key = [0u8; 4];
        stream.read_exact(&mut key).await.map_err(|e| e.to_string())?;
        Some(key)
    } else {
        None
    };

    let mut payload = vec![0u8; len as usize];
    stream
        .read_exact(&mut payload)
        .await
        .map_err(|e| e.to_string())?;
    if let Some(mask) = mask_key {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
    }
    Ok(Some((opcode, payload)))
}

async fn write_ws_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> Result<(), String> {
    let mut frame = Vec::with_capacity(payload.len() + 10);
    frame.push(0x80 | (opcode & 0x0F));
    if payload.len() < 126 {
        frame.push(payload.len() as u8);
    } else if payload.len() <= u16::MAX as usize {
        frame.push(126);
        frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(payload.len() as u64).to_be_bytes());
    }
    frame.extend_from_slice(payload);
    stream.write_all(&frame).await.map_err(|e| e.to_string())
}

fn compute_ws_accept(ws_key: &str) -> String {
    let mut input = Vec::with_capacity(ws_key.len() + WS_GUID.len());
    input.extend_from_slice(ws_key.as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    let digest = sha1_digest(&input);
    BASE64.encode(digest)
}

/// Minimal FIPS 180-4 SHA-1 implementation solely for RFC 6455 `Sec-WebSocket-Accept` in tests.
fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, &word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}
