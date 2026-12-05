//! End-to-end offline tests for `HomiesEngine` covering Secret Chats, full chat operations,
//! bounded 100-message viewport windowing, Forum & Bot Topics, unmodified Channel Sponsored
//! Messages, flicker-free streaming drafts, and Dual-Plane Agent View with strict plane isolation.

mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use homies_core::{
    CoreCommand, CoreError, CoreEvent, HomiesEngine, LocalIndexStore, GENERAL_TOPIC_ID,
    MAX_VIEWPORT_MESSAGES, SINGLE_DEVICE_NOTICE,
};
use homies_hermes::AgentEndpoint;
use homies_security::{MasterKey, MediaVault, MemoryKeyStore, ProxyConfig, ProxyKind};
use homies_tdlib::{
    AuthorizationState, Chat, ChatFolderInfo, ChatList, ChatType, ConnectionState, FormattedText,
    Message, MessageContent, MockTdTransport, PendingTextMessage, PrivacyStartupConfig, SecretChat,
    SecretChatState, TdClient, TdError, TdUpdate, TextEntity, TextEntityType,
};
use serde_json::{json, Value};
use tempfile::{tempdir, TempDir};
use tokio::time::sleep;

use common::{spawn_mock_hermes, MockHermesState, TEST_SESSION_TOKEN};

fn build_engine() -> (HomiesEngine<MockTdTransport>, MockTdTransport, TempDir) {
    let dir = tempdir().expect("tempdir");
    let transport = MockTdTransport::new();
    let td_client = TdClient::new(transport.clone());
    let keystore = Arc::new(MemoryKeyStore::new());
    let key = MasterKey::generate();
    let vault = MediaVault::open(dir.path().join("vault"), key.clone()).expect("open vault");
    let store = LocalIndexStore::open_at(dir.path().join("index.sqlite3"), key.clone())
        .expect("open store");
    let engine = HomiesEngine::new(td_client, keystore, vault, store, key).expect("init engine");
    (engine, transport, dir)
}

fn td_message_json(chat_id: i64, msg_id: i64, text: &str, thread_id: i64) -> Value {
    json!({
        "@type": "message",
        "id": msg_id,
        "chat_id": chat_id,
        "message_thread_id": thread_id,
        "is_outgoing": true,
        "date": 1_700_000_000 + msg_id,
        "edit_date": 0,
        "content": {
            "@type": "messageText",
            "text": { "@type": "formattedText", "text": text, "entities": [] }
        }
    })
}

#[tokio::test]
async fn full_secret_chat_lifecycle_and_passcode_lock_wipe() {
    let (engine, transport, dir) = build_engine();
    let secret_chat_id = 77;
    let chat_id = -2_000_000_077i64;
    let raw_key_hash: Vec<u8> = (0xA0u8..0xC0u8).collect();
    let encoded_key_hash = BASE64.encode(&raw_key_hash);

    transport.register_static_response(
        "createNewSecretChat",
        json!({
            "@type": "chat",
            "id": chat_id,
            "type": { "@type": "chatTypeSecret", "secret_chat_id": secret_chat_id, "user_id": 9001 },
            "title": "Cipher Peer",
            "unread_count": 0,
            "message_auto_delete_time": 0,
            "positions": []
        }),
    );
    transport.register_static_response(
        "getSecretChat",
        json!({
            "@type": "secretChat",
            "id": secret_chat_id,
            "user_id": 9001,
            "state": { "@type": "secretChatStateReady" },
            "is_outbound": true,
            "key_hash": encoded_key_hash,
            "layer": 144
        }),
    );

    // 1. Create Secret Chat
    let created = engine
        .dispatch(CoreCommand::CreateSecretChat { user_id: 9001 })
        .await
        .expect("create secret chat");
    match created {
        CoreEvent::ChatUpdated { chat } => {
            assert!(chat.is_secret);
            assert_eq!(chat.secret_chat_id, Some(secret_chat_id));
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // 2. Receive Ready state via TDLib update
    engine
        .process_td_update(TdUpdate::SecretChat(SecretChat {
            id: secret_chat_id,
            user_id: 9001,
            state: SecretChatState::Ready,
            is_outbound: true,
            key_hash: encoded_key_hash.clone(),
            layer: 144,
        }))
        .await;

    // 3. Inspect visual fingerprint
    let fp_ev = engine
        .dispatch(CoreCommand::InspectSecretChatFingerprint { secret_chat_id })
        .await
        .expect("inspect fingerprint");
    match fp_ev {
        CoreEvent::SecretFingerprintReady {
            secret_chat_id: sid,
            fingerprint,
        } => {
            assert_eq!(sid, secret_chat_id);
            assert!(fingerprint.hex_grouped.starts_with("A0A1 A2A3"));
            assert_eq!(fingerprint.single_device_notice, SINGLE_DEVICE_NOTICE);
            for row in fingerprint.grid_4x4 {
                for cell in row {
                    assert!(cell <= 3);
                }
            }
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // 4. Set self-destruct TTL and observe screenshot notice
    engine
        .dispatch(CoreCommand::SetChatAutoDeleteTime { chat_id, ttl: 30 })
        .await
        .expect("set ttl");
    engine
        .process_td_update(TdUpdate::NewMessage(Message {
            id: 10,
            chat_id,
            message_thread_id: 0,
            sender: None,
            is_outgoing: false,
            date: 1_700_000_010,
            edit_date: 0,
            reply_to_message_id: None,
            content: MessageContent::ScreenshotTaken,
            reply_markup: None,
            reactions: Vec::new(),
        }))
        .await;
    let snap = engine.snapshot().await;
    let secret_summary = snap.chats.iter().find(|c| c.id == chat_id).expect("chat present");
    assert_eq!(secret_summary.message_auto_delete_time, 30);
    assert_eq!(
        secret_summary.last_message_preview.as_deref(),
        Some("Screenshot taken")
    );

    // 5. Ingest Secret Chat plaintext media -> shredded & vaulted + TDLib deleteFile called
    let plaintext_file = dir.path().join("tdlib_secret_download.bin");
    fs::write(&plaintext_file, b"TOP-SECRET-EPHEMERAL-MEDIA-BYTES").expect("write plaintext");
    engine
        .dispatch(CoreCommand::IngestSecretMedia {
            chat_id,
            media_id: "sec-media-1".to_string(),
            mime_type: "application/octet-stream".to_string(),
            plaintext_path: plaintext_file.display().to_string(),
            td_file_id: Some(404),
        })
        .await
        .expect("ingest secret media");

    assert!(!plaintext_file.exists(), "plaintext file must be shredded and removed");
    assert_eq!(
        engine
            .media_guard()
            .read_secret_media(chat_id, "sec-media-1")
            .expect("read vaulted media"),
        b"TOP-SECRET-EPHEMERAL-MEDIA-BYTES"
    );
    assert!(
        transport
            .recorded_requests()
            .iter()
            .any(|r| r["@type"] == "deleteFile" && r["file_id"] == 404),
        "TDLib deleteFile must be called after vault ingestion"
    );

    // 6. CloseSecretChat -> vaulted media for this chat is permanently purged
    let closed_ev = engine
        .dispatch(CoreCommand::CloseSecretChat {
            secret_chat_id,
            chat_id: None,
        })
        .await
        .expect("close secret chat");
    match closed_ev {
        CoreEvent::SecretChatUpdated { secret_chat } => {
            assert_eq!(secret_chat.state, SecretChatState::Closed);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    assert!(
        engine
            .media_guard()
            .read_secret_media(chat_id, "sec-media-1")
            .is_err(),
        "closing secret chat must purge all vaulted media for that chat"
    );

    // 7. Passcode LockApp / UnlockWithPasscode enforcement
    engine.set_passcode("correct-horse-battery").expect("set passcode");
    let another_pt = dir.path().join("lock_wipe_test.bin");
    fs::write(&another_pt, b"WIPE-ON-LOCK").expect("write pt");
    engine
        .dispatch(CoreCommand::IngestSecretMedia {
            chat_id,
            media_id: "sec-media-lock".to_string(),
            mime_type: "image/png".to_string(),
            plaintext_path: another_pt.display().to_string(),
            td_file_id: None,
        })
        .await
        .expect("ingest lock media");

    engine.dispatch(CoreCommand::LockApp).await.expect("lock app");
    assert!(engine.snapshot().await.locked);
    assert!(engine.media_guard().read_secret_media(chat_id, "sec-media-lock").is_err());

    // Commands blocked while locked
    let blocked = engine
        .dispatch(CoreCommand::SearchChats {
            query: "a".to_string(),
            limit: 5,
        })
        .await
        .expect_err("locked engine must reject commands");
    assert!(matches!(blocked, CoreError::Locked(_)));

    // Wrong passcode rejected
    assert!(engine
        .dispatch(CoreCommand::UnlockWithPasscode {
            passcode: "wrong-passcode-123".to_string(),
        })
        .await
        .is_err());
    assert!(engine.snapshot().await.locked);

    // Right passcode unlocks
    engine
        .dispatch(CoreCommand::UnlockWithPasscode {
            passcode: "correct-horse-battery".to_string(),
        })
        .await
        .expect("unlock");
    assert!(!engine.snapshot().await.locked);
}

#[tokio::test]
async fn full_chat_operations_multi_account_and_bounded_viewport_window() {
    let (engine, transport, _dir) = build_engine();

    // Multi-account add + switch
    engine
        .dispatch(CoreCommand::AddAccount {
            account_id: Some("work".to_string()),
            display_name: "Work".to_string(),
            phone_hint: Some("+15550101".to_string()),
        })
        .await
        .expect("add work");
    engine
        .dispatch(CoreCommand::AddAccount {
            account_id: Some("personal".to_string()),
            display_name: "Personal".to_string(),
            phone_hint: None,
        })
        .await
        .expect("add personal");
    engine
        .dispatch(CoreCommand::SwitchAccount {
            account_id: "personal".to_string(),
        })
        .await
        .expect("switch personal");
    assert_eq!(
        engine.snapshot().await.active_account_id.as_deref(),
        Some("personal")
    );

    // Pre-auth privacy, proxy, kill-switch, and auth methods
    engine
        .dispatch(CoreCommand::AddProxy {
            proxy: ProxyConfig {
                server: "127.0.0.1".to_string(),
                port: 1080,
                kind: ProxyKind::Socks5 {
                    username: None,
                    password: None,
                },
                enabled: true,
            },
        })
        .await
        .expect("add proxy");
    engine
        .dispatch(CoreCommand::SetKillSwitch { enabled: true })
        .await
        .expect("kill switch on");
    assert!(engine.snapshot().await.health.kill_switch_enabled);
    engine
        .dispatch(CoreCommand::SetKillSwitch { enabled: false })
        .await
        .expect("kill switch off");
    engine
        .dispatch(CoreCommand::ConfigurePrivacy {
            config: PrivacyStartupConfig::default(),
        })
        .await
        .expect("configure privacy");

    engine
        .dispatch(CoreCommand::RequestQrLogin {
            other_user_ids: vec![],
        })
        .await
        .expect("qr login");
    engine
        .dispatch(CoreCommand::SetAuthPhone {
            phone_number: "+15550100".to_string(),
        })
        .await
        .expect("set phone");
    engine
        .dispatch(CoreCommand::SubmitAuthCode {
            code: "12345".to_string(),
        })
        .await
        .expect("submit code");
    engine
        .dispatch(CoreCommand::SubmitAuthPassword {
            password: "cloud-password".to_string(),
        })
        .await
        .expect("submit password");
    engine
        .process_td_update(TdUpdate::AuthorizationState(AuthorizationState::Ready))
        .await;
    engine
        .process_td_update(TdUpdate::ConnectionState {
            state: ConnectionState::Ready,
        })
        .await;

    // Folders + chat list operations
    engine
        .process_td_update(TdUpdate::ChatFolders {
            chat_folders: vec![ChatFolderInfo {
                id: 7,
                name: "Agents".to_string(),
                icon_name: Some("Bots".to_string()),
                color_id: 2,
            }],
            main_chat_list_position: 0,
        })
        .await;
    engine
        .dispatch(CoreCommand::SelectFolder {
            chat_list: ChatList::Folder { folder_id: 7 },
        })
        .await
        .expect("select folder");
    engine
        .dispatch(CoreCommand::LoadChats {
            chat_list: ChatList::Main,
            limit: 50,
        })
        .await
        .expect("load chats");

    let chat_id = 5001;
    engine
        .process_td_update(TdUpdate::NewChat(Chat {
            id: chat_id,
            chat_type: ChatType::Private { user_id: 5001 },
            title: "Engineering".to_string(),
            unread_count: 1,
            last_read_inbox_message_id: 0,
            last_read_outbox_message_id: 0,
            message_auto_delete_time: 0,
            is_pinned: false,
            mute_for: 0,
            positions: Vec::new(),
            view_as_topics: false,
        }))
        .await;

    engine
        .dispatch(CoreCommand::TogglePinChat {
            chat_list: ChatList::Main,
            chat_id,
            is_pinned: true,
        })
        .await
        .expect("pin chat");
    engine
        .dispatch(CoreCommand::ToggleArchiveChat {
            chat_id,
            archive: true,
        })
        .await
        .expect("archive chat");
    engine
        .dispatch(CoreCommand::SetChatMute {
            chat_id,
            mute_for: 3600,
            use_default_mute_for: false,
        })
        .await
        .expect("mute chat");
    engine
        .dispatch(CoreCommand::SetChatDraft {
            chat_id,
            message_thread_id: 0,
            text: Some("Draft in progress".to_string()),
            reply_to_message_id: None,
        })
        .await
        .expect("set draft");

    // Bounded 100-message viewport windowing: return 135 messages from getChatHistory
    let initial_135: Vec<Value> = (1..=135)
        .map(|i| td_message_json(chat_id, i, &format!("msg #{i}"), 0))
        .collect();
    transport.enqueue_response("getChatHistory", Ok(json!({ "messages": initial_135 })));

    let open_ev = engine
        .dispatch(CoreCommand::OpenChat { chat_id })
        .await
        .expect("open chat");
    match open_ev {
        CoreEvent::MessagesUpdated {
            messages,
            has_more_history,
            oldest_message_id,
            ..
        } => {
            assert_eq!(messages.len(), MAX_VIEWPORT_MESSAGES);
            assert!(has_more_history);
            assert_eq!(oldest_message_id, Some(36));
            assert_eq!(messages.last().unwrap().id, 135);
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // LoadMoreHistory pagination
    let older_page: Vec<Value> = (1..=35)
        .map(|i| td_message_json(chat_id, i, &format!("older #{i}"), 0))
        .collect();
    transport.enqueue_response("getChatHistory", Ok(json!({ "messages": older_page })));
    let paged = engine
        .dispatch(CoreCommand::LoadMoreHistory {
            chat_id,
            from_message_id: None,
            limit: 35,
        })
        .await
        .expect("load more history");
    match paged {
        CoreEvent::MessagesUpdated {
            messages,
            oldest_message_id,
            ..
        } => {
            assert_eq!(messages.len(), MAX_VIEWPORT_MESSAGES);
            assert_eq!(oldest_message_id, Some(1));
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // Full messaging suite: send/reply/quote/schedule/entities, edit, delete, forward, pin, react, poll, inline button, search
    transport.register_static_response(
        "sendMessage",
        td_message_json(chat_id, 200, "Hello bold world", 0),
    );
    transport.register_static_response(
        "editMessageText",
        td_message_json(chat_id, 200, "Hello edited world", 0),
    );
    transport.register_static_response(
        "forwardMessages",
        json!({ "messages": [td_message_json(chat_id, 201, "Forwarded copy", 0)] }),
    );
    transport.register_static_response(
        "getCallbackQueryAnswer",
        json!({ "@type": "callbackQueryAnswer", "text": "Action confirmed", "show_alert": false, "url": "" }),
    );
    transport.register_static_response("searchChats", json!({ "chat_ids": [chat_id] }));
    transport.register_static_response(
        "searchChatMessages",
        json!({ "messages": [td_message_json(chat_id, 200, "Hello edited world", 0)] }),
    );

    engine
        .dispatch(CoreCommand::SendText {
            chat_id,
            text: "Hello bold world".to_string(),
            entities: vec![TextEntity {
                offset: 6,
                length: 4,
                entity_type: TextEntityType::Bold,
            }],
            reply_to_message_id: Some(135),
            quote_text: Some(FormattedText::plain("msg #135")),
            message_thread_id: 0,
            schedule_date: Some(1_800_000_000),
            disable_notification: true,
        })
        .await
        .expect("send text");
    engine
        .dispatch(CoreCommand::EditMessage {
            chat_id,
            message_id: 200,
            text: "Hello edited world".to_string(),
            entities: vec![],
        })
        .await
        .expect("edit message");
    engine
        .dispatch(CoreCommand::ForwardMessages {
            chat_id,
            from_chat_id: chat_id,
            message_ids: vec![200],
            send_copy: true,
            remove_caption: false,
        })
        .await
        .expect("forward");
    engine
        .dispatch(CoreCommand::PinMessage {
            chat_id,
            message_id: 200,
            pin: true,
            disable_notification: true,
            only_for_self: false,
        })
        .await
        .expect("pin message");
    engine
        .dispatch(CoreCommand::ToggleReaction {
            chat_id,
            message_id: 200,
            emoji: "🔥".to_string(),
            add: true,
            is_big: false,
        })
        .await
        .expect("react");
    engine
        .dispatch(CoreCommand::VotePoll {
            chat_id,
            message_id: 200,
            option_ids: vec![0, 2],
        })
        .await
        .expect("vote poll");
    let cb = engine
        .dispatch(CoreCommand::ClickInlineButton {
            chat_id,
            message_id: 200,
            payload_base64: BASE64.encode(b"confirm:200"),
        })
        .await
        .expect("click inline");
    match cb {
        CoreEvent::CommandAck { detail, .. } => {
            assert_eq!(detail["text"], "Action confirmed");
        }
        other => panic!("unexpected event: {other:?}"),
    }
    let sc = engine
        .dispatch(CoreCommand::SearchChats {
            query: "Eng".to_string(),
            limit: 10,
        })
        .await
        .expect("search chats");
    match sc {
        CoreEvent::CommandAck { detail, .. } => assert_eq!(detail["chat_ids"], json!([chat_id])),
        other => panic!("unexpected event: {other:?}"),
    }
    let sm = engine
        .dispatch(CoreCommand::SearchMessages {
            chat_id,
            query: "edited".to_string(),
            from_message_id: 0,
            offset: 0,
            limit: 10,
            message_thread_id: 0,
        })
        .await
        .expect("search messages");
    match sm {
        CoreEvent::CommandAck { detail, .. } => {
            assert_eq!(detail["messages"].as_array().unwrap().len(), 1);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    engine
        .dispatch(CoreCommand::DeleteMessages {
            chat_id,
            message_ids: vec![201],
            revoke: true,
        })
        .await
        .expect("delete messages");
}

#[tokio::test]
async fn forum_topics_bot_degradation_sponsored_messages_and_streaming_drafts() {
    let (engine, transport, _dir) = build_engine();
    let forum_id = -100_4200;
    let bot_id = 777_001;
    let channel_id = -100_9900;

    transport.register_static_response(
        "getForumTopics",
        json!({
            "topics": [
                { "info": { "message_thread_id": 1, "name": "General", "is_general": true } },
                { "info": { "message_thread_id": 400, "name": "Roadmap", "is_general": false } }
            ]
        }),
    );
    transport.register_static_response(
        "createForumTopic",
        json!({ "message_thread_id": 401, "name": "Security", "is_general": false }),
    );

    engine
        .dispatch(CoreCommand::LoadForumTopics {
            chat_id: forum_id,
            query: String::new(),
            limit: 20,
        })
        .await
        .expect("load topics");
    engine
        .dispatch(CoreCommand::CreateForumTopic {
            chat_id: forum_id,
            name: "Security".to_string(),
            icon_custom_emoji_id: None,
        })
        .await
        .expect("create topic");
    engine
        .dispatch(CoreCommand::EditForumTopic {
            chat_id: forum_id,
            message_thread_id: 401,
            name: "Security & Privacy".to_string(),
            edit_icon_custom_emoji: false,
            icon_custom_emoji_id: None,
        })
        .await
        .expect("edit topic");
    engine
        .dispatch(CoreCommand::ToggleTopicClosed {
            chat_id: forum_id,
            message_thread_id: 401,
            is_closed: true,
        })
        .await
        .expect("close topic");

    // General topic deletion is rejected locally
    assert!(engine
        .dispatch(CoreCommand::DeleteForumTopic {
            chat_id: forum_id,
            message_thread_id: GENERAL_TOPIC_ID,
        })
        .await
        .is_err());

    // updateDeleteMessages deleting root ID 400 infers topic deletion
    let del_events = engine
        .process_td_update(TdUpdate::DeleteMessages {
            chat_id: forum_id,
            message_ids: vec![400],
            is_permanent: true,
            from_cache: false,
        })
        .await;
    assert!(del_events.iter().any(|e| matches!(
        e,
        CoreEvent::TopicUpdated { chat_id, topic }
            if *chat_id == forum_id && topic.message_thread_id == 400 && topic.is_deleted
    )));

    // Bot Threaded Mode BOT_TOPIC_WRONG_HOME recovery -> flat mode fallback
    transport.enqueue_response(
        "sendMessage",
        Ok(json!({ "@type": "error", "code": 400, "message": "BOT_TOPIC_WRONG_HOME" })),
    );
    let degraded = engine
        .dispatch(CoreCommand::SendText {
            chat_id: bot_id,
            text: "Hi bot".to_string(),
            entities: vec![],
            reply_to_message_id: None,
            quote_text: None,
            message_thread_id: 999,
            schedule_date: None,
            disable_notification: false,
        })
        .await
        .expect("BOT_TOPIC_WRONG_HOME must recover cleanly without error");
    assert!(matches!(
        degraded,
        CoreEvent::BotTopicDegraded { chat_id, .. } if chat_id == bot_id
    ));
    assert!(engine.snapshot().await.degraded_bot_chats.contains(&bot_id));

    // Next send to degraded bot chat automatically forces message_thread_id = 0
    transport.enqueue_response(
        "sendMessage",
        Ok(td_message_json(bot_id, 55, "Hi bot flat", 0)),
    );
    engine
        .dispatch(CoreCommand::SendText {
            chat_id: bot_id,
            text: "Hi bot flat".to_string(),
            entities: vec![],
            reply_to_message_id: None,
            quote_text: None,
            message_thread_id: 999,
            schedule_date: None,
            disable_notification: false,
        })
        .await
        .expect("flat send succeeds");
    let last_send = transport
        .recorded_requests()
        .into_iter()
        .rev()
        .find(|r| r["@type"] == "sendMessage")
        .expect("sendMessage recorded");
    assert_eq!(last_send["message_thread_id"], 0);

    // Channel Sponsored Messages preserved unmodified (ToS 3.3)
    transport.register_static_response(
        "getChatSponsoredMessages",
        json!({
            "messages": [
                {
                    "message_id": 8881,
                    "is_recommended": true,
                    "can_be_reported": true,
                    "title": "Official Channel Sponsor",
                    "sponsor": { "url": "https://t.me/sponsor_channel", "info": "Sponsored disclosure" },
                    "content": {
                        "@type": "messageText",
                        "text": { "@type": "formattedText", "text": "Unmodified ad body", "entities": [] }
                    }
                }
            ]
        }),
    );
    let sp_ev = engine
        .dispatch(CoreCommand::LoadSponsoredMessages { chat_id: channel_id })
        .await
        .expect("load sponsored");
    match sp_ev {
        CoreEvent::SponsoredMessagesLoaded { chat_id, messages } => {
            assert_eq!(chat_id, channel_id);
            assert_eq!(messages.len(), 1);
            assert_eq!(messages[0].message.sponsor_title, "Official Channel Sponsor");
            assert_eq!(
                messages[0].message.sponsor_url.as_deref(),
                Some("https://t.me/sponsor_channel")
            );
            assert_eq!(
                messages[0].message.additional_info.as_deref(),
                Some("Sponsored disclosure")
            );
            assert!(!messages[0].viewed);
        }
        other => panic!("unexpected event: {other:?}"),
    }
    engine
        .dispatch(CoreCommand::ViewSponsoredMessage {
            chat_id: channel_id,
            message_id: 8881,
            is_media_click: false,
            from_fullscreen: false,
        })
        .await
        .expect("view sponsored");
    assert!(engine.snapshot().await.sponsored_messages[&channel_id][0].viewed);

    // Streaming draft coalescer via TdUpdate -> finalized on real message
    engine
        .process_td_update(TdUpdate::PendingTextMessage(PendingTextMessage {
            chat_id: bot_id,
            forum_topic_id: 0,
            draft_id: 1001,
            text: FormattedText::plain("<tg-thinking>Reasoning..."),
        }))
        .await;
    engine
        .process_td_update(TdUpdate::PendingTextMessage(PendingTextMessage {
            chat_id: bot_id,
            forum_topic_id: 0,
            draft_id: 1001,
            text: FormattedText::plain("<tg-thinking>Reason"),
        }))
        .await;
    assert_eq!(
        engine.snapshot().await.draft_streams[0].thinking_text,
        "Reasoning..."
    );
    engine
        .process_td_update(TdUpdate::NewMessage(Message {
            id: 56,
            chat_id: bot_id,
            message_thread_id: 0,
            sender: None,
            is_outgoing: false,
            date: 1_700_000_056,
            edit_date: 0,
            reply_to_message_id: None,
            content: MessageContent::Text {
                text: FormattedText::plain("Final reply"),
            },
            reply_markup: None,
            reactions: Vec::new(),
        }))
        .await;
    assert!(engine.snapshot().await.draft_streams.is_empty());
}

#[tokio::test]
async fn dual_plane_agent_view_live_loopback_and_strict_plane_isolation() {
    let mock_state = Arc::new(MockHermesState::default());
    let addr = spawn_mock_hermes(Arc::clone(&mock_state)).await;
    let base_url = format!("http://{addr}");

    let (engine, transport, _dir) = build_engine();

    // Seed Plane A Telegram chat
    let tg_chat_id = 3001;
    engine
        .process_td_update(TdUpdate::ConnectionState {
            state: ConnectionState::Ready,
        })
        .await;
    engine
        .process_td_update(TdUpdate::NewChat(Chat {
            id: tg_chat_id,
            chat_type: ChatType::Private { user_id: 3001 },
            title: "Telegram Peer".to_string(),
            unread_count: 0,
            last_read_inbox_message_id: 0,
            last_read_outbox_message_id: 0,
            message_auto_delete_time: 0,
            is_pinned: false,
            mute_for: 0,
            positions: Vec::new(),
            view_as_topics: false,
        }))
        .await;

    // Register & connect Plane B Hermes Agent over real loopback HTTP+WS
    let endpoint = AgentEndpoint::new("hermes-main", "Hermes Main", &base_url)
        .with_profile("default")
        .with_role_tag("coordinator");
    engine
        .dispatch(CoreCommand::RegisterAgent {
            endpoint,
            session_token: Some(TEST_SESSION_TOKEN.to_string()),
        })
        .await
        .expect("register agent");
    engine
        .dispatch(CoreCommand::ConnectAgent {
            agent_id: "hermes-main".to_string(),
            session_token: None,
        })
        .await
        .expect("connect agent via keystore token");

    let snap_connected = engine.snapshot().await;
    assert_eq!(snap_connected.health.hermes_connected_agents, 1);
    assert_eq!(snap_connected.agents[0].session_id.as_deref(), Some("sess-core-1"));

    // Profiles, transcript, and subagent control RPCs
    engine
        .dispatch(CoreCommand::ListAgentProfiles {
            agent_id: "hermes-main".to_string(),
        })
        .await
        .expect("list profiles");
    let tr = engine
        .dispatch(CoreCommand::LoadAgentTranscript {
            agent_id: "hermes-main".to_string(),
            session_id: "sess-core-1".to_string(),
            cursor: None,
            limit: Some(20),
        })
        .await
        .expect("load transcript");
    match tr {
        CoreEvent::CommandAck { detail, .. } => {
            assert_eq!(detail["items"].as_array().unwrap().len(), 2);
            assert_eq!(detail["next_cursor"], "cur-2");
        }
        other => panic!("unexpected event: {other:?}"),
    }
    engine
        .dispatch(CoreCommand::ListSubagents {
            agent_id: "hermes-main".to_string(),
        })
        .await
        .expect("list subagents");
    engine
        .dispatch(CoreCommand::TailSubagent {
            agent_id: "hermes-main".to_string(),
            subagent_id: "sub-1".to_string(),
        })
        .await
        .expect("tail subagent");
    engine
        .dispatch(CoreCommand::SteerSubagent {
            agent_id: "hermes-main".to_string(),
            subagent_id: "sub-1".to_string(),
            message: "focus on tests".to_string(),
        })
        .await
        .expect("steer subagent");
    engine
        .dispatch(CoreCommand::InterruptSubagent {
            agent_id: "hermes-main".to_string(),
            subagent_id: "sub-1".to_string(),
        })
        .await
        .expect("interrupt subagent");

    // Live streaming run: thinking.delta + tool.call + tool.result + srq-1 approval
    engine
        .dispatch(CoreCommand::SendAgentMessage {
            agent_id: "hermes-main".to_string(),
            session_id: Some("sess-core-1".to_string()),
            text: "run release check".to_string(),
        })
        .await
        .expect("send agent message");

    // Wait briefly for streaming events + srq-1 interactive prompt
    let mut got_prompt = false;
    for _ in 0..40 {
        let snap = engine.snapshot().await;
        let agent = &snap.agents[0];
        if !agent.pending_prompts.is_empty() && !agent.tool_events.is_empty() {
            assert!(agent.streaming_thinking.contains("Inspecting workspace"));
            assert_eq!(agent.tool_events[0].name, "terminal");
            assert!(agent.tool_events[0].completed);
            assert_eq!(agent.pending_prompts[0].id, "srq-1");
            got_prompt = true;
            break;
        }
        sleep(Duration::from_millis(25)).await;
    }
    assert!(got_prompt, "expected live thinking, tool call, and srq-1 prompt");

    // Approve srq-1 and verify server records response and streams final message.delta + completed
    engine
        .dispatch(CoreCommand::RespondAgentPrompt {
            agent_id: "hermes-main".to_string(),
            request_id: "srq-1".to_string(),
            result: json!({ "approved": true }),
        })
        .await
        .expect("respond srq-1");

    let mut completed = false;
    for _ in 0..40 {
        let snap = engine.snapshot().await;
        let agent = &snap.agents[0];
        if agent.run_status.as_deref() == Some("completed") {
            assert!(agent.streaming_text.contains("Approved and executed cleanly."));
            assert!(agent.pending_prompts.is_empty());
            completed = true;
            break;
        }
        sleep(Duration::from_millis(25)).await;
    }
    assert!(completed, "expected message.delta and completed run status after srq-1 approval");
    assert_eq!(
        mock_state.prompt_replies.lock().await.get("srq-1"),
        Some(&json!({ "approved": true }))
    );

    // ISOLATION TEST 1: Plane A Telegram error leaves Plane B connected and functional!
    transport.enqueue_response(
        "sendMessage",
        Err(TdError::ApiError {
            code: 503,
            message: "Telegram DC temporarily unreachable".to_string(),
        }),
    );
    let tg_err = engine
        .dispatch(CoreCommand::SendText {
            chat_id: tg_chat_id,
            text: "fail plane A".to_string(),
            entities: vec![],
            reply_to_message_id: None,
            quote_text: None,
            message_thread_id: 0,
            schedule_date: None,
            disable_notification: false,
        })
        .await
        .expect_err("Plane A should return error");
    assert!(matches!(tg_err, CoreError::Tdlib(_)));

    let snap_after_tg_err = engine.snapshot().await;
    assert!(snap_after_tg_err.health.telegram_last_error.is_some());
    assert_eq!(snap_after_tg_err.health.hermes_connected_agents, 1);
    assert!(snap_after_tg_err.agents[0].connected);
    // Plane B RPC still succeeds cleanly
    engine
        .dispatch(CoreCommand::ListAgentProfiles {
            agent_id: "hermes-main".to_string(),
        })
        .await
        .expect("Plane B must remain functional after Plane A error");

    // ISOLATION TEST 2: Plane B server disconnect leaves Plane A chats unaffected!
    let _ = mock_state.force_close_tx.send(true);
    let mut disconnected = false;
    for _ in 0..40 {
        let snap = engine.snapshot().await;
        if !snap.agents[0].connected {
            disconnected = true;
            break;
        }
        sleep(Duration::from_millis(25)).await;
    }
    assert!(disconnected, "Plane B agent should transition to disconnected");

    // Plane A chat state is untouched and Plane A sendMessage still succeeds
    transport.enqueue_response(
        "sendMessage",
        Ok(td_message_json(tg_chat_id, 900, "Plane A still alive", 0)),
    );
    engine
        .dispatch(CoreCommand::SendText {
            chat_id: tg_chat_id,
            text: "Plane A still alive".to_string(),
            entities: vec![],
            reply_to_message_id: None,
            quote_text: None,
            message_thread_id: 0,
            schedule_date: None,
            disable_notification: false,
        })
        .await
        .expect("Plane A must remain unaffected after Plane B disconnect");
    let final_snap = engine.snapshot().await;
    assert!(final_snap.chats.iter().any(|c| c.id == tg_chat_id));
    assert_eq!(final_snap.health.hermes_connected_agents, 0);
}
