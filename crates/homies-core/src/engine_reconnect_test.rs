//! Unit tests for disconnect state cleanup and bounded jittered reconnect backoff.

use std::sync::Arc;
use std::time::Duration;

use homies_hermes::{ServerPromptKind, ServerPromptRequest};
use homies_security::{MasterKey, MemoryKeyStore};
use serde_json::json;
use tempfile::tempdir;

use super::*;
use crate::state::{DirectChatRecord, GatewayRuntimeState};
use crate::store::LocalIndexStore;

#[test]
fn reconnect_backoff_schedule_is_bounded_and_jittered() {
    let expected_bases = [500_u64, 1_000, 2_000, 5_000, 15_000, 15_000, 15_000];
    for (attempt, base) in expected_bases.iter().enumerate() {
        let min_d = reconnect_backoff_delay(attempt, 0.0);
        let max_d = reconnect_backoff_delay(attempt, 1.0);
        assert_eq!(min_d, Duration::from_millis((base * 8) / 10));
        assert_eq!(max_d, Duration::from_millis((base * 12) / 10));
        let mid = reconnect_backoff_delay(attempt, 0.5);
        assert_eq!(mid, Duration::from_millis(*base));
    }
}

#[tokio::test]
async fn disconnect_clears_runtime_session_id_and_sets_needs_resubscribe() {
    let dir = tempdir().unwrap();
    let store =
        LocalIndexStore::open_at(dir.path().join("index.sqlite3"), MasterKey::generate()).unwrap();
    let engine = Arc::new(
        HomiesEngine::new(
            Arc::new(MemoryKeyStore::new()),
            store,
            MasterKey::generate(),
        )
        .unwrap(),
    );

    {
        let mut st = engine.state.write().await;
        st.gateways.insert(
            "gw-1".into(),
            GatewayRuntimeState {
                endpoint_id: "gw-1".into(),
                connected: true,
                connecting: true,
                live_server_requests: vec![ServerPromptRequest {
                    id: "srq-1".into(),
                    kind: ServerPromptKind::Approval,
                    prompt: "Run?".into(),
                    options: vec!["once".into()],
                    metadata: json!({}),
                }],
                ..Default::default()
            },
        );
        let mut chat = DirectChatRecord::new("dm:inst:s1", "gw-1", "s1", "Chat");
        chat.runtime_session_id = Some("rt-99".into());
        chat.running = true;
        chat.active_admission_id = Some("adm-1".into());
        st.direct_chats.insert("dm:inst:s1".into(), chat);

        let mut other = DirectChatRecord::new("dm:other:s2", "gw-2", "s2", "Other");
        other.runtime_session_id = Some("rt-other".into());
        st.direct_chats.insert("dm:other:s2".into(), other);
    }

    engine.mark_gateway_disconnected("gw-1").await;

    let st = engine.state.read().await;
    let gw = &st.gateways["gw-1"];
    assert!(!gw.connected);
    assert!(!gw.connecting);
    assert!(gw.live_server_requests.is_empty());

    let chat = &st.direct_chats["dm:inst:s1"];
    assert!(chat.runtime_session_id.is_none());
    assert!(chat.needs_resubscribe);
    assert!(chat.running, "disconnect must not clear open turn");
    assert_eq!(chat.active_admission_id.as_deref(), Some("adm-1"));

    let other = &st.direct_chats["dm:other:s2"];
    assert_eq!(other.runtime_session_id.as_deref(), Some("rt-other"));
    assert!(!other.needs_resubscribe);
}
