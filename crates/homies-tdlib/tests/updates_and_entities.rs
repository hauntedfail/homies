//! Exhaustive parsing and round-trip tests for text entities, message content
//! variants, and all `TdUpdate` variants.

use homies_tdlib::{
    AuthorizationState, ChatList, ConnectionState, FormattedText, MessageContent, MockTdTransport,
    SecretChatState, TdClient, TdUpdate, TextEntity, TextEntityType,
};
use serde_json::json;

#[test]
fn all_text_entity_types_roundtrip_tdlib_json() {
    let variants = vec![
        TextEntityType::Bold,
        TextEntityType::Italic,
        TextEntityType::Underline,
        TextEntityType::Strikethrough,
        TextEntityType::Spoiler,
        TextEntityType::Code,
        TextEntityType::Pre {
            language: "text".to_string(),
        },
        TextEntityType::PreCode {
            language: "rust".to_string(),
        },
        TextEntityType::BlockQuote,
        TextEntityType::ExpandableBlockQuote,
        TextEntityType::TextUrl {
            url: "https://example.org".to_string(),
        },
        TextEntityType::Mention,
        TextEntityType::Hashtag,
        TextEntityType::BotCommand,
        TextEntityType::CustomEmoji {
            custom_emoji_id: 5368324170671202286,
        },
    ];

    for entity_type in variants {
        let entity = TextEntity {
            offset: 2,
            length: 6,
            entity_type: entity_type.clone(),
        };
        let wire = entity.to_tdlib_json();
        let parsed = TextEntity::from_json(&wire).expect("parse entity");
        assert_eq!(parsed, entity);
    }

    let ft = FormattedText {
        text: "hello".to_string(),
        entities: vec![TextEntity {
            offset: 0,
            length: 5,
            entity_type: TextEntityType::Spoiler,
        }],
    };
    assert_eq!(FormattedText::from_json(&ft.to_tdlib_json()), ft);
}

#[test]
fn all_message_content_variants_parse_from_tdlib_json() {
    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messagePhoto",
            "photo": { "sizes": [{ "photo": { "id": 11 } }, { "photo": { "id": 22 } }] },
            "caption": { "text": "pic" },
            "has_spoiler": true
        })),
        MessageContent::Photo {
            file_id: 22,
            has_spoiler: true,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageVideo",
            "video": { "duration": 15, "video": { "id": 33 } },
            "has_spoiler": false
        })),
        MessageContent::Video {
            file_id: 33,
            duration: 15,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageAnimation",
            "animation": { "duration": 4, "animation": { "id": 44 } }
        })),
        MessageContent::Animation {
            file_id: 44,
            duration: 4,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageVoiceNote",
            "voice_note": { "duration": 9, "waveform": "AQID", "voice": { "id": 55 } }
        })),
        MessageContent::VoiceNote {
            file_id: 55,
            duration: 9,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageAudio",
            "audio": { "duration": 180, "title": "Track", "performer": "Artist", "audio": { "id": 66 } }
        })),
        MessageContent::Audio {
            file_id: 66,
            duration: 180,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageDocument",
            "document": { "file_name": "doc.pdf", "mime_type": "application/pdf", "document": { "id": 77 } }
        })),
        MessageContent::Document { file_id: 77, .. }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageSticker",
            "sticker": { "emoji": "smile", "width": 512, "height": 512, "sticker": { "id": 88 } }
        })),
        MessageContent::Sticker {
            file_id: 88,
            width: 512,
            height: 512,
            ..
        }
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messagePoll",
            "poll": {
                "id": "999",
                "question": { "text": "Best OS?" },
                "options": [{ "text": { "text": "Linux" }, "voter_count": 5, "vote_percentage": 100, "is_chosen": true }],
                "total_voter_count": 5,
                "is_anonymous": true,
                "is_closed": false,
                "type": { "@type": "pollTypeRegular", "allow_multiple_answers": false }
            }
        })),
        MessageContent::Poll { poll } if poll.id == 999 && poll.options.len() == 1
    ));

    assert!(matches!(
        MessageContent::from_json(&json!({
            "@type": "messageLocation",
            "location": { "latitude": 35.68, "longitude": 139.76 }
        })),
        MessageContent::Location { latitude, longitude } if (latitude - 35.68).abs() < 1e-6 && (longitude - 139.76).abs() < 1e-6
    ));

    assert_eq!(
        MessageContent::from_json(&json!({ "@type": "messageChatChangeTitle", "title": "New" })),
        MessageContent::ChatChangeTitle {
            title: "New".to_string()
        }
    );
    assert_eq!(
        MessageContent::from_json(&json!({ "@type": "messageForumTopicCreated", "name": "Ops" })),
        MessageContent::ForumTopicCreated {
            name: "Ops".to_string()
        }
    );
    assert_eq!(
        MessageContent::from_json(&json!({ "@type": "messageForumTopicEdited", "name": "Ops2" })),
        MessageContent::ForumTopicEdited {
            name: "Ops2".to_string()
        }
    );
    assert_eq!(
        MessageContent::from_json(&json!({ "@type": "messageScreenshotTaken" })),
        MessageContent::ScreenshotTaken
    );
    assert_eq!(
        MessageContent::from_json(&json!({
            "@type": "messageChatSetMessageAutoDeleteTime",
            "message_auto_delete_time": 86400
        })),
        MessageContent::ChatSetMessageAutoDeleteTime {
            message_auto_delete_time: 86400
        }
    );
    assert_eq!(
        MessageContent::from_json(&json!({ "@type": "messageCall" })),
        MessageContent::Unsupported
    );
}

#[tokio::test]
async fn all_td_update_variants_parse_and_broadcast_via_mock_transport() {
    let mock = MockTdTransport::new();
    let client = TdClient::new(mock.clone());
    let mut rx = client.subscribe_updates();

    let frames = vec![
        json!({ "@type": "updateAuthorizationState", "authorization_state": { "@type": "authorizationStateWaitPassword", "password_hint": "pet", "has_recovery_email_address": true } }),
        json!({ "@type": "updateNewChat", "chat": { "id": 10, "type": { "@type": "chatTypeSupergroup", "supergroup_id": 20, "is_channel": false, "is_forum": true }, "title": "Dev Forum", "view_as_topics": true } }),
        json!({ "@type": "updateChatLastMessage", "chat_id": 10, "last_message": { "id": 1, "chat_id": 10, "date": 100, "content": { "@type": "messageText", "text": { "text": "hi" } } }, "positions": [{ "list": { "@type": "chatListMain" }, "order": "999", "is_pinned": true }] }),
        json!({ "@type": "updateChatPosition", "chat_id": 10, "position": { "list": { "@type": "chatListArchive" }, "order": "50", "is_pinned": false } }),
        json!({ "@type": "updateChatReadInbox", "chat_id": 10, "last_read_inbox_message_id": 1, "unread_count": 0 }),
        json!({ "@type": "updateChatReadOutbox", "chat_id": 10, "last_read_outbox_message_id": 2 }),
        json!({ "@type": "updateChatDraftMessage", "chat_id": 10, "draft_message": { "date": 101, "input_message_text": { "text": { "text": "wip" } } }, "positions": [] }),
        json!({ "@type": "updateMessageContent", "chat_id": 10, "message_id": 1, "new_content": { "@type": "messageText", "text": { "text": "updated" } } }),
        json!({ "@type": "updateMessageEdited", "chat_id": 10, "message_id": 1, "edit_date": 105 }),
        json!({ "@type": "updateDeleteMessages", "chat_id": 10, "message_ids": [1, 2], "is_permanent": true, "from_cache": false }),
        json!({ "@type": "updateSecretChat", "secret_chat": { "id": 5, "user_id": 9, "state": { "@type": "secretChatStateClosed" }, "is_outbound": false, "key_hash": "AA==", "layer": 144 } }),
        json!({ "@type": "updateForumTopicInfo", "chat_id": 10, "info": { "message_thread_id": 42, "name": "Topic", "is_general": false, "is_closed": false, "is_pinned": false, "is_hidden": false, "is_deleted": false } }),
        json!({ "@type": "updateFile", "file": { "id": 7, "size": 500, "expected_size": 500, "local": { "path": "tmp.bin", "is_downloading_active": false, "is_downloading_completed": true, "downloaded_size": 500 } } }),
        json!({ "@type": "updateChatFolders", "chat_folders": [{ "id": 3, "name": { "text": { "text": "Agents" } }, "icon": { "name": "Bots" }, "color_id": 2 }], "main_chat_list_position": 0 }),
        json!({ "@type": "updateConnectionState", "state": { "@type": "connectionStateWaitingForNetwork" } }),
    ];

    for frame in &frames {
        mock.push_raw_update(frame.clone());
    }

    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::AuthorizationState(AuthorizationState::WaitPassword {
            has_recovery_email_address: true,
            ..
        })
    ));
    assert!(matches!(rx.recv().await.unwrap(), TdUpdate::NewChat(c) if c.view_as_topics));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::ChatLastMessage {
            chat_id: 10,
            last_message: Some(_),
            ..
        }
    ));
    assert!(
        matches!(rx.recv().await.unwrap(), TdUpdate::ChatPosition { chat_id: 10, position } if position.list == ChatList::Archive)
    );
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::ChatReadInbox {
            chat_id: 10,
            unread_count: 0,
            ..
        }
    ));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::ChatReadOutbox {
            chat_id: 10,
            last_read_outbox_message_id: 2
        }
    ));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::ChatDraftMessage {
            chat_id: 10,
            draft_message: Some(_),
            ..
        }
    ));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::MessageContent {
            chat_id: 10,
            message_id: 1,
            ..
        }
    ));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::MessageEdited {
            chat_id: 10,
            edit_date: 105,
            ..
        }
    ));
    assert!(matches!(
        rx.recv().await.unwrap(),
        TdUpdate::DeleteMessages {
            chat_id: 10,
            is_permanent: true,
            ..
        }
    ));
    assert!(
        matches!(rx.recv().await.unwrap(), TdUpdate::SecretChat(sc) if sc.state == SecretChatState::Closed)
    );
    assert!(
        matches!(rx.recv().await.unwrap(), TdUpdate::ForumTopicInfo { chat_id: 10, info } if info.message_thread_id == 42)
    );
    assert!(
        matches!(rx.recv().await.unwrap(), TdUpdate::File(f) if f.id == 7 && f.is_downloading_completed)
    );
    assert!(
        matches!(rx.recv().await.unwrap(), TdUpdate::ChatFolders { chat_folders, .. } if chat_folders.len() == 1 && chat_folders[0].name == "Agents")
    );
    assert_eq!(
        rx.recv().await.unwrap(),
        TdUpdate::ConnectionState {
            state: ConnectionState::WaitingForNetwork,
        }
    );
}
