//! Integration tests for multi-gateway room deduplication, subject-mismatch fallback,
//! 1-click cross-gateway Multiplayer orchestration, and unified waiting-card routing.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

use futures_util::{SinkExt, StreamExt};
use homies_core::{
    aggregate_rooms, CoreCommand, GatewayRawSnapshot, GroupMemberSpec, HomiesEngine,
    LocalIndexStore, RoomTransportKind, WaitingItemKind,
};
use homies_hermes::{
    parse_ndjson_frames, AgentEndpoint, ConduitLink, GatewayAuthMode, IncomingFrame, Room,
    RoomApprovalItem, RoomCopy, RoomCopyState, RoomDraft, RoomMember, RpcNotification, RpcResponse,
    GATEWAY_SUBPROTOCOL,
};
use homies_security::{KeyStore, MasterKey, MemoryKeyStore};
use serde_json::{json, Value};
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_tungstenite::accept_hdr_async;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::http::header::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

#[test]
fn aggregator_deduplicates_host_and_copy_and_detects_subject_mismatch() {
    let words_a = vec!["alpha", "bravo", "charlie", "delta"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    let words_b = vec!["echo", "foxtrot", "golf", "hotel"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();

    // Case 1: Room 1 is visible on Host A (`groups.list`) AND on Member B (`/rooms/copies`).
    // Must merge into ONE unified room with HostRpc transport and BOTH gateway labels.
    let room_1 = Room {
        room_id: "conduit-room-1".to_string(),
        name: "Ops Council".to_string(),
        authority_gateway_id: "auth-a".to_string(),
        members: vec![
            RoomMember {
                member_id: Some("default".to_string()),
                profile: Some("default".to_string()),
                handle: Some("m1n1".to_string()),
                display_name: Some("M1N1".to_string()),
                target: Some(json!({"kind": "local"})),
                ..Default::default()
            },
            RoomMember {
                member_id: Some("l123-1".to_string()),
                profile: Some("default".to_string()),
                handle: Some("meari".to_string()),
                display_name: Some("Meari".to_string()),
                target: Some(json!({"kind": "peer", "link": "link-ab"})),
                ..Default::default()
            },
        ],
        updated_at: 1700.0,
        latest_seq: Some(4),
        ..Default::default()
    };

    // Case 2: Room 2 was started on Host A under a different login subject (in `drafts` as
    // `started`, missing from `hosted_rooms`), while Member B has it in `copies`.
    // Must merge into ONE room with MemberCopy transport AND a subject_mismatch_notice.
    let draft_2 = RoomDraft {
        room_id: "conduit-room-2".to_string(),
        name: "Legacy Subject Room".to_string(),
        status: "started".to_string(),
        home_install_id: Some("auth-a".to_string()),
        links: vec!["link-ab".to_string()],
        started_at: Some(1650.0),
        created_at: 1640.0,
        ..Default::default()
    };

    let mut copy_auths = HashMap::new();
    copy_auths.insert("conduit-room-1".to_string(), "auth-a".to_string());
    copy_auths.insert("conduit-room-2".to_string(), "auth-a".to_string());

    let snap_a = GatewayRawSnapshot {
        gateway_id: "m1n1".to_string(),
        display_name: "M1N1".to_string(),
        authority_gateway_id: Some("auth-a".to_string()),
        identity_words: words_a.clone(),
        links: vec![ConduitLink {
            id: "link-ab".to_string(),
            name: "Meari".to_string(),
            status: "linked".to_string(),
            words: words_b.clone(),
            own_link: true,
            ..Default::default()
        }],
        hosted_rooms: vec![room_1],
        drafts: vec![draft_2],
        ..Default::default()
    };

    let snap_b = GatewayRawSnapshot {
        gateway_id: "meari".to_string(),
        display_name: "Meari".to_string(),
        authority_gateway_id: Some("auth-b".to_string()),
        identity_words: words_b,
        links: vec![ConduitLink {
            id: "link-ba".to_string(),
            name: "M1N1".to_string(),
            status: "linked".to_string(),
            words: words_a,
            own_link: true,
            ..Default::default()
        }],
        copies: vec![
            RoomCopy {
                room_id: "conduit-room-1".to_string(),
                name: "Ops Council".to_string(),
                link: "link-ba".to_string(),
                status: "started".to_string(),
                last_seq: 4,
                latest_seq: 4,
                updated_at: 1700.0,
                ..Default::default()
            },
            RoomCopy {
                room_id: "conduit-room-2".to_string(),
                name: "Legacy Subject Room".to_string(),
                link: "link-ba".to_string(),
                status: "started".to_string(),
                state: RoomCopyState {
                    working: true,
                    ..Default::default()
                },
                last_seq: 2,
                latest_seq: 2,
                updated_at: 1660.0,
                ..Default::default()
            },
        ],
        copy_authorities: copy_auths,
        room_approvals: vec![RoomApprovalItem {
            run_id: "run-9".to_string(),
            request_id: "appr-9".to_string(),
            room_id: "conduit-room-1".to_string(),
            room: "Ops Council".to_string(),
            agent: "meari".to_string(),
            description: "Run git status".to_string(),
            command: "git status".to_string(),
            choices: vec!["once".to_string(), "deny".to_string()],
            ..Default::default()
        }],
        ..Default::default()
    };

    let (rooms, waiting) = aggregate_rooms(&[snap_a, snap_b]);
    assert_eq!(rooms.len(), 2, "must deduplicate into exactly 2 rooms");

    let r1 = rooms
        .iter()
        .find(|r| r.room_id == "conduit-room-1")
        .unwrap();
    assert_eq!(r1.transport, RoomTransportKind::HostRpc);
    assert_eq!(r1.primary_gateway_id, "m1n1");
    assert_eq!(r1.gateway_labels, vec!["M1N1", "Meari"]);
    assert!(r1.subject_mismatch_notice.is_none());
    assert!(r1.is_own_fleet);

    let r2 = rooms
        .iter()
        .find(|r| r.room_id == "conduit-room-2")
        .unwrap();
    assert_eq!(r2.transport, RoomTransportKind::MemberCopy);
    assert_eq!(r2.primary_gateway_id, "meari");
    assert!(r2.working);
    assert!(r2
        .subject_mismatch_notice
        .as_deref()
        .unwrap()
        .contains("different login subject"));

    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].kind, WaitingItemKind::RoomApproval);
    assert_eq!(waiting[0].gateway_id, "meari");
}

#[derive(Default)]
struct MockNodeState {
    id: String,
    words: Vec<String>,
    peer_words: Vec<String>,
    linked: bool,
    own: bool,
    draft_started: bool,
    posted_copy_texts: Vec<String>,
    sent_host_texts: Vec<String>,
}

async fn spawn_mock_node(state: Arc<Mutex<MockNodeState>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let st = Arc::clone(&state);
            tokio::spawn(async move {
                let _ = serve_node(stream, st).await;
            });
        }
    });
    addr
}

async fn serve_node(mut stream: TcpStream, state: Arc<Mutex<MockNodeState>>) -> Result<(), String> {
    let mut peek = [0u8; 512];
    let n = stream.peek(&mut peek).await.map_err(|e| e.to_string())?;
    let head = String::from_utf8_lossy(&peek[..n]);
    if head.starts_with("GET /api/ws") {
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
                if let IncomingFrame::ServerRequest(req) = frame {
                    let st = state.lock().await;
                    let res = match req.method.as_str() {
                        "profiles.list" => {
                            json!({"profiles": [{"name": "default", "display_name": st.id, "active": true}]})
                        }
                        "session.list" => {
                            json!({"sessions": [{"session_id": "s1", "id": "s1", "title": format!("{} Main", st.id), "message_count": 0, "running": false}]})
                        }
                        "subagent.list" => json!({"subagents": []}),
                        "groups.capabilities" => {
                            json!({"protocol_version": 2, "driver": true, "persistent_process": true, "authority_gateway_id": format!("auth-{}", st.id), "room_link": {}, "features": [], "methods": [], "max_log_limit": 500, "seatable_profiles": ["default"]})
                        }
                        "groups.list" => {
                            if st.id == "host" && st.draft_started {
                                json!({"rooms": [{
                                    "room_id": "conduit-orch-1",
                                    "name": "Cross Fleet",
                                    "authority_gateway_id": "auth-host",
                                    "members": [
                                        {"member_id": "default", "profile": "default", "handle": "alpha", "display_name": "Alpha", "target": {"kind": "local"}},
                                        {"member_id": "lpeer-1", "profile": "default", "handle": "beta", "display_name": "Beta", "target": {"kind": "peer", "link": "l-host"}}
                                    ],
                                    "updated_at": 1700.0
                                }]})
                            } else {
                                json!({"rooms": []})
                            }
                        }
                        "groups.state" => {
                            json!({"room": {"room_id": "conduit-orch-1", "name": "Cross Fleet", "authority_gateway_id": "auth-host", "members": []}, "driver_status": {"running": true, "working": false, "blocked": false, "counts": {}, "pending_actions": [], "member_activity": [], "peer_routes": []}})
                        }
                        "groups.log" => {
                            json!({"events": [], "cursor": 0, "latest_seq": 0, "has_more": false, "authority": {"gateway_id": "auth-host", "epoch": 1}})
                        }
                        "groups.send" => {
                            drop(st);
                            let mut st_mut = state.lock().await;
                            if let Some(t) = req
                                .params
                                .as_ref()
                                .and_then(|p| p["payload"]["text"].as_str())
                            {
                                st_mut.sent_host_texts.push(t.to_string());
                            }
                            json!({"event": {"room_id": "conduit-orch-1", "seq": 1, "event_id": "e1", "kind": "message.user", "actor": {"kind": "user", "id": "u1"}, "payload": {"text": "hi"}, "created_at": 1700.0}, "accepted": true})
                        }
                        _ => json!({"ok": true}),
                    };
                    let reply = RpcResponse::ok(req.id, res).to_ndjson_line().unwrap();
                    sink.send(Message::Text(reply.into()))
                        .await
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        return Ok(());
    }

    let mut buf = vec![0u8; 8192];
    let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
    let req = String::from_utf8_lossy(&buf[..n]);
    let (head_part, body_part) = req.split_once("\r\n\r\n").unwrap_or((&req, ""));
    let first = head_part.lines().next().unwrap_or_default();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default();

    let mut st = state.lock().await;
    let body = match (method, path) {
        ("GET", "/api/health") => json!({"ok": true, "version": "0.24.0", "auth_required": false}),
        ("GET", "/api/plugins/conduit_push/capabilities") => {
            json!({"ok": true, "plugin_version": "0.247.3"})
        }
        ("GET", "/api/plugins/conduit_push/rooms/setup") => {
            json!({"ok": true, "ready": true, "needs": [], "blockers": []})
        }
        ("GET", "/api/plugins/conduit_push/rooms/identity") => {
            json!({"ok": true, "words": st.words, "crypto": true})
        }
        ("GET", "/api/plugins/conduit_push/rooms/links") => {
            if st.linked {
                let lid = if st.id == "host" { "l-host" } else { "l-peer" };
                json!({"ok": true, "links": [{"id": lid, "name": "Peer", "status": "linked", "words": st.peer_words, "own": st.own, "their_own": st.own, "own_link": st.own}]})
            } else {
                json!({"ok": true, "links": []})
            }
        }
        ("POST", "/api/plugins/conduit_push/rooms/links/invites") => {
            json!({"ok": true, "url": "conduit://link/test-invite", "words": st.words})
        }
        ("POST", "/api/plugins/conduit_push/rooms/links") => {
            st.linked = true;
            json!({"ok": true, "link": {"id": "l-peer", "name": "Host", "status": "linked", "words": st.peer_words}})
        }
        ("PUT", "/api/plugins/conduit_push/rooms/links/own") => {
            st.linked = true;
            st.own = true;
            let lid = if st.id == "host" { "l-host" } else { "l-peer" };
            json!({"ok": true, "link": {"id": lid, "name": "Peer", "status": "linked", "words": st.peer_words, "own": true, "their_own": true, "own_link": true}})
        }
        ("POST", "/api/plugins/conduit_push/rooms/drafts") => {
            st.draft_started = true;
            json!({"ok": true, "draft": {"room_id": "conduit-orch-1", "name": "Cross Fleet", "status": "started"}})
        }
        ("GET", "/api/plugins/conduit_push/rooms/drafts") => {
            if st.id == "host" && st.draft_started {
                json!({"ok": true, "drafts": [{"room_id": "conduit-orch-1", "name": "Cross Fleet", "status": "started", "home_install_id": "auth-host", "links": ["l-host"]}]})
            } else {
                json!({"ok": true, "drafts": []})
            }
        }
        ("GET", "/api/plugins/conduit_push/rooms/copies") => json!({"ok": true, "copies": []}),
        ("GET", "/api/plugins/conduit_push/rooms/invites") => json!({"ok": true, "invites": []}),
        ("GET", "/api/plugins/conduit_push/rooms/approvals") => {
            json!({"ok": true, "approvals": []})
        }
        ("GET", "/api/plugins/conduit_push/waiting") => {
            json!({"ok": true, "approvals": [], "clarify": [], "questions": []})
        }
        ("POST", "/api/plugins/conduit_push/sessions/latest-preview") => {
            json!({"ok": true, "previews": {}})
        }
        ("POST", "/api/plugins/conduit_push/rooms/copies/messages") => {
            let v: Value = serde_json::from_str(body_part).unwrap_or_default();
            if let Some(t) = v["text"].as_str() {
                st.posted_copy_texts.push(t.to_string());
            }
            json!({"ok": true})
        }
        _ => json!({"ok": true}),
    };
    let s = body.to_string();
    let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{s}", s.len());
    stream
        .write_all(resp.as_bytes())
        .await
        .map_err(|e| e.to_string())
}

#[tokio::test]
async fn engine_orchestrates_cross_gateway_group_and_sends_message() {
    let words_a = vec!["one", "two", "three", "four"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    let words_b = vec!["five", "six", "seven", "eight"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();

    let st_host = Arc::new(Mutex::new(MockNodeState {
        id: "host".into(),
        words: words_a.clone(),
        peer_words: words_b.clone(),
        linked: true,
        ..Default::default()
    }));
    let st_peer = Arc::new(Mutex::new(MockNodeState {
        id: "peer".into(),
        words: words_b,
        peer_words: words_a,
        linked: true,
        ..Default::default()
    }));

    let addr_host = spawn_mock_node(Arc::clone(&st_host)).await;
    let addr_peer = spawn_mock_node(Arc::clone(&st_peer)).await;

    let dir = tempdir().unwrap();
    let key = MasterKey::generate();
    let store = LocalIndexStore::open_at(dir.path().join("idx.sqlite3"), key.clone()).unwrap();
    let ks: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
    let engine = Arc::new(HomiesEngine::new(ks, store, key).unwrap());

    engine
        .dispatch(CoreCommand::RegisterGateway {
            endpoint: AgentEndpoint::new("gw-host", "Host", format!("http://{addr_host}"))
                .with_auth_mode(GatewayAuthMode::Token),
            secret: "tok-a".into(),
            cf_access_client_secret: None,
        })
        .await
        .unwrap();

    engine
        .dispatch(CoreCommand::RegisterGateway {
            endpoint: AgentEndpoint::new("gw-peer", "Peer", format!("http://{addr_peer}"))
                .with_auth_mode(GatewayAuthMode::Token),
            secret: "tok-b".into(),
            cf_access_client_secret: None,
        })
        .await
        .unwrap();

    engine
        .dispatch(CoreCommand::CreateGroup {
            name: "Cross Fleet".into(),
            host_gateway_id: "gw-host".into(),
            members: vec![
                GroupMemberSpec {
                    gateway_id: "gw-host".into(),
                    profile: "default".into(),
                    handle: "alpha".into(),
                    display_name: "Alpha".into(),
                },
                GroupMemberSpec {
                    gateway_id: "gw-peer".into(),
                    profile: "default".into(),
                    handle: "beta".into(),
                    display_name: "Beta".into(),
                },
            ],
            mark_own_fleet: true,
        })
        .await
        .unwrap();

    let snap = engine.snapshot().await;
    assert_eq!(snap.health.connected_gateways, 2);
    assert_eq!(snap.health.active_groups, 1);
    assert_eq!(
        snap.open_conversation_id.as_deref(),
        Some("room:conduit-orch-1")
    );

    engine
        .dispatch(CoreCommand::SendMessage {
            conversation_id: "room:conduit-orch-1".into(),
            text: "@beta check status".into(),
            thread_id: None,
            model: None,
            intent_id: None,
            reasoning_effort: None,
            attachments: Vec::new(),
        })
        .await
        .unwrap();

    let serialized = serde_json::to_value(CoreCommand::SendMessage {
        conversation_id: "dm:gw-alpha:s-1".into(),
        text: "analyze diff".into(),
        thread_id: None,
        model: Some("group/makima".into()),
        intent_id: None,
        reasoning_effort: Some("high".into()),
        attachments: Vec::new(),
    })
    .unwrap();
    assert!(serialized.get("attachments").is_none());
    assert_eq!(serialized["model"], "group/makima");
    assert_eq!(serialized["reasoning_effort"], "high");

    let cfg_serialized = serde_json::to_value(CoreCommand::SetSessionConfig {
        conversation_id: "dm:gw-alpha:s-1".into(),
        model: Some("claude-sonnet-4-6".into()),
        provider: Some("anthropic".into()),
        reasoning_effort: Some("medium".into()),
    })
    .unwrap();
    assert_eq!(cfg_serialized["command"], "set_session_config");
    assert_eq!(cfg_serialized["provider"], "anthropic");

    let room_cfg_err = engine
        .dispatch(CoreCommand::SetSessionConfig {
            conversation_id: "room:conduit-orch-1".into(),
            model: Some("group/makima".into()),
            provider: None,
            reasoning_effort: None,
        })
        .await
        .unwrap_err();
    assert!(room_cfg_err.to_string().contains("Multi-gateway rooms"));

    assert_eq!(
        st_host.lock().await.sent_host_texts,
        vec!["@beta check status".to_string()]
    );
}
