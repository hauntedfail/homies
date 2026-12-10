//! Integration tests covering Secret Chats, Bot Forums + `BOT_TOPIC_WRONG_HOME`,
//! Channel Sponsored Messages, `updatePendingTextMessage`, `RichMessage`,
//! messaging/media/polls/reactions/keyboards/drafts/search, and `TdUpdate::from_json`.

use homies_tdlib::{
    ChatList, ChatNotificationSettings, ChatType, ConnectionState, DraftMessage, FormattedText,
    InlineKeyboardButton, MessageContent, MockTdTransport, ReplyMarkup, RichMessageBlock,
    SecretChatState, SendTextOptions, TdClient, TdError, TdUpdate, TextEntity, TextEntityType,
    UserTypeBot,
};
use serde_json::json;

#[tokio::test]
async fn secret_chat_lifecycle_and_serialization() {
    let mock = MockTdTransport::new();
    mock.register_static_response(
        "createNewSecretChat",
        json!({
            "@type": "chat",
            "id": -2000000001_i64,
            "type": { "@type": "chatTypeSecret", "secret_chat_id": 77, "user_id": 9001 },
            "title": "Alice",
            "unread_count": 0,
            "message_auto_delete_time": 60
        }),
    );
    mock.register_static_response(
        "getSecretChat",
        json!({
            "@type": "secretChat",
            "id": 77,
            "user_id": 9001,
            "state": { "@type": "secretChatStateReady" },
            "is_outbound": true,
            "key_hash": "YWJjZGVmMTIzNDU2",
            "layer": 144
        }),
    );

    let client = TdClient::new(mock.clone());
    let chat = client.create_new_secret_chat(9001).await.expect("create");
    assert_eq!(
        chat.chat_type,
        ChatType::Secret {
            secret_chat_id: 77,
            user_id: 9001
        }
    );

    let secret = client.get_secret_chat(77).await.expect("get secret chat");
    assert_eq!(secret.state, SecretChatState::Ready);
    assert!(secret.is_outbound);
    assert_eq!(secret.key_hash, "YWJjZGVmMTIzNDU2");
    assert_eq!(secret.layer, 144);

    client
        .set_chat_message_auto_delete_time(chat.id, 300)
        .await
        .expect("set ttl");
    client.close_secret_chat(77).await.expect("close");

    let serialized = serde_json::to_string(&secret).expect("serialize secret chat");
    let roundtrip: homies_tdlib::SecretChat =
        serde_json::from_str(&serialized).expect("deserialize secret chat");
    assert_eq!(roundtrip, secret);
}

#[tokio::test]
async fn bot_forum_and_bot_topic_wrong_home_recovery() {
    let bot_type = UserTypeBot::from_json(&json!({
        "@type": "userTypeBot",
        "has_topics": true,
        "allows_users_to_create_topics": true,
        "has_topic_sidebar": true
    }))
    .expect("parse userTypeBot");
    assert!(bot_type.has_topics);
    assert!(bot_type.allows_users_to_create_topics);
    assert!(bot_type.has_topic_sidebar);

    let mock = MockTdTransport::new();
    let bot_chat_id = 555_001;

    // First send without topic triggers BOT_TOPIC_WRONG_HOME.
    mock.enqueue_response(
        "sendMessage",
        Ok(json!({
            "@type": "error",
            "code": 400,
            "message": "BOT_TOPIC_WRONG_HOME"
        })),
    );
    // Topic creation succeeds and returns a new thread id.
    mock.register_static_response(
        "createForumTopic",
        json!({
            "@type": "forumTopicInfo",
            "message_thread_id": 4096,
            "name": "Session 1",
            "icon": { "custom_emoji_id": "5210952531676504517" },
            "is_general": false,
            "is_closed": false,
            "is_pinned": false,
            "is_hidden": false,
            "is_deleted": false
        }),
    );
    // Retried send succeeds on thread 4096.
    mock.enqueue_response(
        "sendMessage",
        Ok(json!({
            "@type": "message",
            "id": 1001,
            "chat_id": bot_chat_id,
            "message_thread_id": 4096,
            "is_outgoing": true,
            "date": 1700000000,
            "content": {
                "@type": "messageText",
                "text": { "@type": "formattedText", "text": "hello bot" }
            }
        })),
    );
    mock.register_static_response(
        "getForumTopics",
        json!({
            "@type": "forumTopics",
            "topics": [{
                "@type": "forumTopic",
                "is_pinned": true,
                "info": {
                    "message_thread_id": 1,
                    "name": "General",
                    "is_general": true,
                    "is_closed": false,
                    "is_hidden": false,
                    "is_deleted": false
                }
            }]
        }),
    );

    let client = TdClient::new(mock.clone());
    let err = client
        .send_text_message(SendTextOptions::plain(bot_chat_id, "hello bot"))
        .await
        .expect_err("expected BOT_TOPIC_WRONG_HOME");
    assert!(err.is_bot_topic_wrong_home());
    assert!(matches!(
        err,
        TdError::BotTopicWrongHome { chat_id, .. } if chat_id == bot_chat_id
    ));

    // Recover by creating a topic and retrying in that thread.
    let topic = client
        .create_forum_topic(bot_chat_id, "Session 1", Some(5210952531676504517))
        .await
        .expect("create topic");
    assert_eq!(topic.message_thread_id, 4096);
    assert_eq!(topic.icon_custom_emoji_id, Some(5210952531676504517));

    let mut retry = SendTextOptions::plain(bot_chat_id, "hello bot");
    retry.message_thread_id = topic.message_thread_id;
    let sent = client.send_text_message(retry).await.expect("retry send");
    assert_eq!(sent.message_thread_id, 4096);

    let topics = client
        .get_forum_topics(bot_chat_id, "", 0, 0, 0, 20)
        .await
        .expect("get topics");
    assert_eq!(topics.len(), 1);
    assert!(topics[0].is_general && topics[0].is_pinned);

    client
        .edit_forum_topic(bot_chat_id, 4096, "Renamed", false, None)
        .await
        .expect("edit topic");
    client
        .toggle_forum_topic_is_closed(bot_chat_id, 4096, true)
        .await
        .expect("close topic");
    client
        .delete_forum_topic(bot_chat_id, 4096)
        .await
        .expect("delete topic");
}

#[tokio::test]
async fn channel_sponsored_messages_are_preserved_unmodified() {
    let mock = MockTdTransport::new();
    let channel_id = -1001234567890_i64;
    mock.register_static_response(
        "getChatSponsoredMessages",
        json!({
            "@type": "sponsoredMessages",
            "messages": [{
                "@type": "sponsoredMessage",
                "message_id": 88001,
                "is_recommended": false,
                "can_be_reported": true,
                "title": "Official Sponsor",
                "sponsor": {
                    "url": "https://example.org/promo",
                    "info": "Paid placement"
                },
                "content": {
                    "@type": "messageText",
                    "text": { "@type": "formattedText", "text": "Check out our release" }
                }
            }]
        }),
    );

    let client = TdClient::new(mock.clone());
    let sponsored = client
        .get_chat_sponsored_messages(channel_id)
        .await
        .expect("sponsored messages");
    assert_eq!(sponsored.len(), 1);
    assert_eq!(sponsored[0].message_id, 88001);
    assert!(sponsored[0].can_be_reported);
    assert_eq!(sponsored[0].sponsor_title, "Official Sponsor");
    assert_eq!(
        sponsored[0].sponsor_url.as_deref(),
        Some("https://example.org/promo")
    );
    assert_eq!(
        sponsored[0].additional_info.as_deref(),
        Some("Paid placement")
    );

    client
        .click_chat_sponsored_message(channel_id, 88001, false, false)
        .await
        .expect("click sponsored");
    assert!(mock
        .recorded_requests()
        .iter()
        .any(|r| r["@type"] == "clickChatSponsoredMessage" && r["message_id"] == 88001));
}

#[test]
fn pending_text_message_rich_message_and_update_parsing() {
    // 1. Live streaming draft (updatePendingTextMessage)
    let pending = TdUpdate::from_json(json!({
        "@type": "updatePendingTextMessage",
        "chat_id": 777,
        "forum_topic_id": 12,
        "draft_id": "900900",
        "text": {
            "@type": "formattedText",
            "text": "streaming...",
            "entities": [{
                "@type": "textEntity",
                "offset": 0,
                "length": 9,
                "type": { "@type": "textEntityTypeItalic" }
            }]
        }
    }));
    match pending {
        TdUpdate::PendingTextMessage(p) => {
            assert_eq!(p.chat_id, 777);
            assert_eq!(p.forum_topic_id, 12);
            assert_eq!(p.draft_id, 900900);
            assert_eq!(p.text.text, "streaming...");
            assert_eq!(p.text.entities.len(), 1);
            assert_eq!(p.text.entities[0].entity_type, TextEntityType::Italic);
        }
        other => panic!("expected PendingTextMessage, got {other:?}"),
    }

    // 2. TDLib 1.8.71 RichMessage blocks
    let rich = MessageContent::from_json(&json!({
        "@type": "messageRichMessage",
        "is_rtl": false,
        "is_full": true,
        "blocks": [
            { "@type": "pageBlockTitle", "title": { "text": "Agent Report" } },
            { "@type": "pageBlockParagraph", "text": { "text": "Summary body." } },
            { "@type": "pageBlockPreformatted", "text": { "text": "fn main() {}" }, "language": "rust" },
            { "@type": "pageBlockBlockQuote", "text": { "text": "Quoted" }, "credit": { "text": "Author" } },
            { "@type": "pageBlockDivider" }
        ]
    }));
    match rich {
        MessageContent::RichMessage {
            blocks,
            is_rtl,
            is_full,
        } => {
            assert!(!is_rtl);
            assert!(is_full);
            assert_eq!(blocks.len(), 5);
            assert_eq!(
                blocks[0],
                RichMessageBlock::Heading {
                    level: 1,
                    text: "Agent Report".to_string()
                }
            );
            assert_eq!(blocks[4], RichMessageBlock::Divider);
        }
        other => panic!("expected RichMessage, got {other:?}"),
    }

    // 3. Screenshot event + inline keyboard + reactions + unknown update fallback
    let msg_update = TdUpdate::from_json(json!({
        "@type": "updateNewMessage",
        "message": {
            "id": 55,
            "chat_id": 100,
            "is_outgoing": false,
            "date": 1700000100,
            "content": { "@type": "messageScreenshotTaken" },
            "reply_markup": {
                "@type": "replyMarkupInlineKeyboard",
                "rows": [[
                    {
                        "text": "Approve",
                        "type": { "@type": "inlineKeyboardButtonTypeCallback", "data": "b2s=" }
                    }
                ]]
            },
            "interaction_info": {
                "reactions": {
                    "reactions": [{
                        "type": { "@type": "reactionTypeEmoji", "emoji": "+" },
                        "total_count": 3,
                        "is_chosen": true
                    }]
                }
            }
        }
    }));
    match msg_update {
        TdUpdate::NewMessage(m) => {
            assert_eq!(m.content, MessageContent::ScreenshotTaken);
            assert_eq!(
                m.reply_markup,
                Some(ReplyMarkup::InlineKeyboard {
                    rows: vec![vec![InlineKeyboardButton::Callback {
                        text: "Approve".to_string(),
                        data: "b2s=".to_string(),
                    }]]
                })
            );
            assert_eq!(m.reactions.len(), 1);
            assert_eq!(m.reactions[0].total_count, 3);
        }
        other => panic!("expected NewMessage, got {other:?}"),
    }

    let conn = TdUpdate::from_json(json!({
        "@type": "updateConnectionState",
        "state": { "@type": "connectionStateConnectingToProxy" }
    }));
    assert_eq!(
        conn,
        TdUpdate::ConnectionState {
            state: ConnectionState::ConnectingToProxy,
        }
    );

    let unknown = TdUpdate::from_json(json!({ "@type": "updateFutureFeature", "x": 1 }));
    assert!(matches!(unknown, TdUpdate::Unknown(_)));
}

#[tokio::test]
async fn messaging_chat_ops_search_and_file_methods_work_end_to_end() {
    let mock = MockTdTransport::new();
    let sample_msg = json!({
        "@type": "message",
        "id": 900,
        "chat_id": 42,
        "is_outgoing": true,
        "date": 1700000200,
        "content": {
            "@type": "messageText",
            "text": { "@type": "formattedText", "text": "hello world" }
        }
    });
    mock.register_static_response("sendMessage", sample_msg.clone());
    mock.register_static_response("editMessageText", sample_msg.clone());
    mock.register_static_response(
        "getChatHistory",
        json!({ "@type": "messages", "messages": [sample_msg.clone()] }),
    );
    mock.register_static_response(
        "forwardMessages",
        json!({ "@type": "messages", "messages": [sample_msg.clone()] }),
    );
    mock.register_static_response(
        "searchChatMessages",
        json!({ "@type": "foundChatMessages", "messages": [sample_msg] }),
    );
    mock.register_static_response(
        "searchChats",
        json!({ "@type": "chats", "chat_ids": [42, 99] }),
    );
    mock.register_static_response(
        "getCallbackQueryAnswer",
        json!({ "@type": "callbackQueryAnswer", "text": "Done", "show_alert": false, "url": "" }),
    );
    mock.register_static_response(
        "downloadFile",
        json!({
            "@type": "file",
            "id": 15,
            "size": 1024,
            "expected_size": 1024,
            "local": {
                "path": "cache/blob.bin",
                "is_downloading_active": false,
                "is_downloading_completed": true,
                "downloaded_size": 1024
            }
        }),
    );

    let client = TdClient::new(mock.clone());
    client.load_chats(ChatList::Main, 50).await.expect("load");
    client.open_chat(42).await.expect("open");
    client.view_messages(42, &[900], true).await.expect("view");
    client
        .set_chat_draft_message(
            42,
            0,
            Some(&DraftMessage {
                reply_to_message_id: Some(899),
                date: 1700000201,
                text: FormattedText::plain("draft"),
            }),
        )
        .await
        .expect("draft");
    client
        .toggle_chat_is_pinned(ChatList::Folder { folder_id: 3 }, 42, true)
        .await
        .expect("pin chat");
    client
        .set_chat_notification_settings(
            42,
            &ChatNotificationSettings {
                mute_for: 3600,
                use_default_mute_for: false,
            },
        )
        .await
        .expect("notify");
    client
        .add_chat_to_list(42, ChatList::Archive)
        .await
        .expect("archive");

    let send_opts = SendTextOptions {
        chat_id: 42,
        message_thread_id: 7,
        reply_to_message_id: Some(899),
        quote_text: Some(FormattedText::plain("quoted")),
        text: FormattedText {
            text: "hello world".to_string(),
            entities: vec![TextEntity {
                offset: 0,
                length: 5,
                entity_type: TextEntityType::Bold,
            }],
        },
        schedule_date: Some(1700009999),
        disable_notification: true,
    };
    let sent = client.send_text_message(send_opts).await.expect("send");
    assert_eq!(sent.id, 900);

    let history = client
        .get_chat_history(42, 0, 0, 20, false)
        .await
        .expect("history");
    assert_eq!(history.len(), 1);

    let edited = client
        .edit_message_text(42, 900, &FormattedText::plain("edited"))
        .await
        .expect("edit");
    assert_eq!(edited.id, 900);

    let forwarded = client
        .forward_messages(99, 42, &[900], true, false)
        .await
        .expect("forward");
    assert_eq!(forwarded.len(), 1);

    client
        .pin_chat_message(42, 900, true, false)
        .await
        .expect("pin");
    client.unpin_chat_message(42, 900).await.expect("unpin");
    client
        .add_message_reaction(42, 900, "👍", false)
        .await
        .expect("add reaction");
    client
        .remove_message_reaction(42, 900, "👍")
        .await
        .expect("remove reaction");
    client
        .set_poll_answer(42, 900, &[0, 2])
        .await
        .expect("poll answer");
    let cb = client
        .get_callback_query_answer(42, 900, "b2s=")
        .await
        .expect("callback");
    assert_eq!(cb.text, "Done");

    let chat_ids = client.search_chats("ali", 10).await.expect("search chats");
    assert_eq!(chat_ids, vec![42, 99]);
    let found = client
        .search_chat_messages(42, "hello", 0, 0, 20, 0)
        .await
        .expect("search msgs");
    assert_eq!(found.len(), 1);

    let file = client
        .download_file(15, 16, 0, 0, true)
        .await
        .expect("download");
    assert!(file.is_downloading_completed);
    client
        .cancel_download_file(15, false)
        .await
        .expect("cancel");
    client.delete_file(15).await.expect("delete file");
    client.delete_messages(42, &[900], true).await.expect("del");
    client.close_chat(42).await.expect("close");
}

#[test]
fn internally_tagged_enums_roundtrip_serde_json_and_proxy_debug_redacts_secrets() {
    use homies_tdlib::TdProxyType;

    let folder = ChatList::Folder { folder_id: 7 };
    let encoded_folder = serde_json::to_string(&folder).expect("serialize ChatList::Folder");
    assert_eq!(encoded_folder, r#"{"kind":"folder","folder_id":7}"#);
    let decoded_folder: ChatList =
        serde_json::from_str(&encoded_folder).expect("deserialize ChatList::Folder");
    assert_eq!(decoded_folder, folder);

    let conn = TdUpdate::ConnectionState {
        state: ConnectionState::Ready,
    };
    let encoded_conn = serde_json::to_string(&conn).expect("serialize TdUpdate::ConnectionState");
    let decoded_conn: TdUpdate =
        serde_json::from_str(&encoded_conn).expect("deserialize TdUpdate::ConnectionState");
    assert_eq!(decoded_conn, conn);

    let socks = TdProxyType::Socks5 {
        username: "alice".to_string(),
        password: "proxy-password-secret".to_string(),
    };
    let mtproto = TdProxyType::Mtproto {
        secret: "ee00112233445566778899aabbccddeeff".to_string(),
    };
    let socks_dbg = format!("{socks:?}");
    let mt_dbg = format!("{mtproto:?}");
    assert!(socks_dbg.contains("[REDACTED]") && !socks_dbg.contains("proxy-password-secret"));
    assert!(
        mt_dbg.contains("[REDACTED]") && !mt_dbg.contains("ee00112233445566778899aabbccddeeff")
    );
}
