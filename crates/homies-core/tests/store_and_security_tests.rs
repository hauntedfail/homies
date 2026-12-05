//! Offline unit and integration tests for encrypted SQLite index, Secret Chat fingerprint and
//! MediaVault shredding, flicker-free DraftCoalescer, and Forum/Bot TopicManager.

use std::fs;

use homies_core::{
    compute_fingerprint, parse_tg_thinking, ChatSummary, CoreError, DraftCoalescer,
    LocalIndexStore, SecretMediaGuard, StoredAccount, TopicManager, GENERAL_TOPIC_ID,
    SINGLE_DEVICE_NOTICE,
};
use homies_hermes::AgentEndpoint;
use homies_security::{MasterKey, MediaVault, SecurityError};
use homies_tdlib::{
    ChatType, FormattedText, ForumTopicInfo, PendingTextMessage, RichMessageBlock, TdError,
    UserTypeBot,
};
use rusqlite::Connection;
use tempfile::tempdir;

#[test]
fn encrypted_store_seals_all_sensitive_columns_and_detects_tampering_and_aad_mismatch() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("homies_index.sqlite3");
    let key = MasterKey::generate();

    let store = LocalIndexStore::open_at(&db_path, key.clone()).expect("open store");
    assert!(!store.salvaged_from_corruption());

    let (journal, secure_delete, foreign_keys) = store.verify_pragmas().expect("verify pragmas");
    assert_eq!(journal, "wal");
    assert!(secure_delete);
    assert!(foreign_keys);

    let secret_account_name = "Alice-Confidential-Account-991";
    let secret_chat_title = "TopSecret-Project-Blackbird-Chat";
    let secret_draft_body = "Meet at pier 7 with launch codes 481516";
    let secret_agent_url = "https://hermes-private-node.internal.example:8443";

    store
        .save_account(&StoredAccount {
            id: "acc-1".to_string(),
            display_name: secret_account_name.to_string(),
            phone_hint: Some("+15550199999".to_string()),
        })
        .expect("save account");

    store
        .save_chat(
            "acc-1",
            &ChatSummary {
                id: 7001,
                chat_type: ChatType::Private { user_id: 42 },
                title: secret_chat_title.to_string(),
                unread_count: 2,
                last_message_preview: Some("Sensitive preview body".to_string()),
                last_message_date: Some(1_700_000_000),
                is_pinned: true,
                is_archived: false,
                mute_for: 0,
                message_auto_delete_time: 60,
                view_as_topics: false,
                is_secret: false,
                secret_chat_id: None,
                positions: Vec::new(),
                draft_text: Some(secret_draft_body.to_string()),
            },
        )
        .expect("save chat 1");

    store
        .save_chat(
            "acc-1",
            &ChatSummary {
                id: 7002,
                chat_type: ChatType::Private { user_id: 43 },
                title: "Secondary-Confidential-Title".to_string(),
                unread_count: 0,
                last_message_preview: None,
                last_message_date: None,
                is_pinned: false,
                is_archived: false,
                mute_for: 0,
                message_auto_delete_time: 0,
                view_as_topics: false,
                is_secret: false,
                secret_chat_id: None,
                positions: Vec::new(),
                draft_text: None,
            },
        )
        .expect("save chat 2");

    store
        .save_draft("acc-1", 7001, 0, secret_draft_body)
        .expect("save draft");

    store
        .save_agent_endpoint(
            &AgentEndpoint::new("agent-alpha", "Private Hermes Node", secret_agent_url)
                .with_profile("ops")
                .with_role_tag("coordinator"),
        )
        .expect("save agent");

    store.checkpoint().expect("checkpoint wal");

    // Round-trip reads decrypt cleanly.
    let accounts = store.load_accounts().expect("load accounts");
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].display_name, secret_account_name);

    let chats = store.load_chats("acc-1").expect("load chats");
    assert_eq!(chats.len(), 2);
    assert_eq!(chats[0].title, secret_chat_title);

    let draft = store
        .load_draft("acc-1", 7001, 0)
        .expect("load draft")
        .expect("draft present");
    assert_eq!(draft, secret_draft_body);

    let agents = store.load_agent_endpoints().expect("load agents");
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0].base_http_url, secret_agent_url);

    drop(store);

    // Inspect raw on-disk SQLite bytes (main file + WAL if present): ZERO plaintext leakage.
    let mut disk_bytes = fs::read(&db_path).expect("read raw sqlite file");
    let wal_path = dir.path().join("homies_index.sqlite3-wal");
    if wal_path.exists() {
        disk_bytes.extend_from_slice(&fs::read(&wal_path).expect("read wal"));
    }
    for forbidden in [
        secret_account_name,
        secret_chat_title,
        secret_draft_body,
        secret_agent_url,
        "Sensitive preview body",
        "+15550199999",
    ] {
        assert!(
            !disk_bytes
                .windows(forbidden.len())
                .any(|w| w == forbidden.as_bytes()),
            "raw SQLite disk bytes leaked plaintext '{forbidden}'"
        );
    }

    // Tamper test 1: swap valid HMX1 blob from chat 7001 into chat 7002 (AAD mismatch must fail).
    {
        let raw_conn = Connection::open(&db_path).expect("raw open");
        let blob_7001: Vec<u8> = raw_conn
            .query_row(
                "SELECT payload_hmx1 FROM chat_index WHERE account_id = 'acc-1' AND chat_id = 7001",
                [],
                |row| row.get(0),
            )
            .expect("select blob 7001");
        assert!(blob_7001.starts_with(b"HMX1"));
        raw_conn
            .execute(
                "UPDATE chat_index SET payload_hmx1 = ?1 WHERE account_id = 'acc-1' AND chat_id = 7002",
                [&blob_7001],
            )
            .expect("swap blob");
    }

    let reopened = LocalIndexStore::open_at(&db_path, key.clone()).expect("reopen");
    let err = reopened
        .load_chats("acc-1")
        .expect_err("AAD mismatch must reject swapped row ciphertext");
    assert!(matches!(err, CoreError::Security(SecurityError::Decryption(_))));

    // Tamper test 2: bit-flip a ciphertext byte in draft_cache.
    drop(reopened);
    {
        let raw_conn = Connection::open(&db_path).expect("raw open");
        let mut draft_blob: Vec<u8> = raw_conn
            .query_row(
                "SELECT payload_hmx1 FROM draft_cache WHERE account_id = 'acc-1' AND chat_id = 7001",
                [],
                |row| row.get(0),
            )
            .expect("select draft blob");
        let last = draft_blob.len() - 1;
        draft_blob[last] ^= 0xFF;
        raw_conn
            .execute(
                "UPDATE draft_cache SET payload_hmx1 = ?1 WHERE account_id = 'acc-1' AND chat_id = 7001",
                [&draft_blob],
            )
            .expect("corrupt draft blob");
    }

    let reopened2 = LocalIndexStore::open_at(&db_path, key).expect("reopen 2");
    let draft_err = reopened2
        .load_draft("acc-1", 7001, 0)
        .expect_err("tampered ciphertext must fail AEAD authentication");
    assert!(matches!(
        draft_err,
        CoreError::Security(SecurityError::Decryption(_))
    ));
}

#[test]
fn store_salvages_corrupted_sqlite_database_via_quick_check() {
    let dir = tempdir().expect("tempdir");
    let db_path = dir.path().join("corrupt.sqlite3");

    // Write garbage bytes simulating a torn/corrupted SQLite file.
    fs::write(&db_path, b"NOT-A-VALID-SQLITE-HEADER-CORRUPTED-BYTES-00000000").expect("write garbage");

    let key = MasterKey::generate();
    let salvaged = LocalIndexStore::open_at(&db_path, key).expect("salvage corrupt db");
    assert!(salvaged.salvaged_from_corruption());

    salvaged
        .save_draft("acc-salvage", 99, 0, "fresh draft after salvage")
        .expect("write after salvage");
    assert_eq!(
        salvaged.load_draft("acc-salvage", 99, 0).expect("read draft"),
        Some("fresh draft after salvage".to_string())
    );
}

#[test]
fn secret_chat_fingerprint_and_media_guard_shredding() {
    // Full >=16-byte key hash
    let key_bytes: Vec<u8> = (0u8..32).collect();
    let fp = compute_fingerprint(&key_bytes);
    assert_eq!(fp.key_byte_len, 32);
    assert!(fp.hex_grouped.starts_with("0001 0203 0405"));
    assert_eq!(fp.single_device_notice, SINGLE_DEVICE_NOTICE);
    for row in fp.grid_4x4 {
        for cell in row {
            assert!(cell <= 3, "grid index must be in 0..=3");
        }
    }

    // Short <16-byte key hash falls back deterministically to SHA-256 (32 bytes)
    let short_fp_a = compute_fingerprint(b"short");
    let short_fp_b = compute_fingerprint(b"short");
    assert_eq!(short_fp_a, short_fp_b);
    assert_eq!(short_fp_a.key_byte_len, 32);

    // MediaVault shredding & per-chat wipe
    let dir = tempdir().expect("tempdir");
    let vault = MediaVault::open(dir.path().join("vault"), MasterKey::generate()).expect("open vault");
    let guard = SecretMediaGuard::new(vault);

    let pt_chat_1 = dir.path().join("secret_photo_1.jpg");
    let pt_chat_2 = dir.path().join("secret_photo_2.jpg");
    fs::write(&pt_chat_1, b"PLAINTEXT-SECRET-IMAGE-ONE").expect("write pt1");
    fs::write(&pt_chat_2, b"PLAINTEXT-SECRET-IMAGE-TWO").expect("write pt2");

    let e1 = guard
        .ingest_secret_file(101, "m1", "image/jpeg", &pt_chat_1)
        .expect("ingest 1");
    let e2 = guard
        .ingest_secret_file(202, "m2", "image/jpeg", &pt_chat_2)
        .expect("ingest 2");

    assert!(!pt_chat_1.exists(), "plaintext file 1 must be shredded");
    assert!(!pt_chat_2.exists(), "plaintext file 2 must be shredded");
    assert!(e1.blob_path.exists());
    assert!(e2.blob_path.exists());

    assert_eq!(
        guard.read_secret_media(101, "m1").expect("decrypt m1"),
        b"PLAINTEXT-SECRET-IMAGE-ONE"
    );

    // Wipe only chat 101; chat 202 remains intact until wipe_all.
    assert_eq!(guard.wipe_chat_media(101).expect("wipe chat 101"), 1);
    assert!(!e1.blob_path.exists());
    assert!(e2.blob_path.exists());
    assert!(guard.read_secret_media(101, "m1").is_err());
    assert_eq!(
        guard.read_secret_media(202, "m2").expect("decrypt m2"),
        b"PLAINTEXT-SECRET-IMAGE-TWO"
    );

    assert_eq!(guard.wipe_all().expect("wipe all"), 1);
    assert!(!e2.blob_path.exists());
}

#[test]
fn flicker_free_draft_coalescer_handles_tg_thinking_and_prevents_rollbacks() {
    let mut coalescer = DraftCoalescer::new();

    // 1. Unclosed streaming <tg-thinking>
    let d1 = coalescer.apply_pending_text(&PendingTextMessage {
        chat_id: 50,
        forum_topic_id: 0,
        draft_id: 900,
        text: FormattedText::plain("<tg-thinking>Analyzing logs"),
    });
    assert!(d1.thinking_open);
    assert_eq!(d1.thinking_text, "Analyzing logs");
    assert_eq!(d1.visible_text, "");
    assert_eq!(d1.revision, 1);

    // 2. Duplicate echo does NOT increment revision or collapse
    let d_dup = coalescer.apply_pending_text(&PendingTextMessage {
        chat_id: 50,
        forum_topic_id: 0,
        draft_id: 900,
        text: FormattedText::plain("<tg-thinking>Analyzing logs"),
    });
    assert_eq!(d_dup.revision, 1);
    assert_eq!(d_dup.thinking_text, "Analyzing logs");

    // 3. Transient shorter rollback echo on same draft_id is ignored (zero flicker)
    let d_short = coalescer.apply_pending_text(&PendingTextMessage {
        chat_id: 50,
        forum_topic_id: 0,
        draft_id: 900,
        text: FormattedText::plain("<tg-thinking>Analy"),
    });
    assert_eq!(d_short.revision, 1);
    assert_eq!(d_short.thinking_text, "Analyzing logs");

    // 4. Streaming partial closing tag suffix does not leak raw tag fragments
    let partial = parse_tg_thinking("<tg-thinking>Analyzing logs</tg-thin");
    assert!(partial.thinking_open);
    assert_eq!(partial.thinking_text, "Analyzing logs");
    assert_eq!(partial.visible_text, "");

    // 5. Closing </tg-thinking> followed by visible reply
    let d2 = coalescer.apply_pending_text(&PendingTextMessage {
        chat_id: 50,
        forum_topic_id: 0,
        draft_id: 900,
        text: FormattedText::plain("<tg-thinking>Analyzing logs done.</tg-thinking>\nHere is the fix."),
    });
    assert!(!d2.thinking_open);
    assert_eq!(d2.thinking_text, "Analyzing logs done.");
    assert_eq!(d2.visible_text, "Here is the fix.");
    assert_eq!(d2.revision, 2);

    // 6. RichMessage blocks update in place without collapsing on empty/duplicate blocks
    let blocks = vec![
        RichMessageBlock::Paragraph {
            text: "<tg-thinking>Step 2</tg-thinking>Structured answer".to_string(),
        },
        RichMessageBlock::Preformatted {
            text: "cargo test".to_string(),
            language: "bash".to_string(),
        },
    ];
    let r1 = coalescer.apply_rich_blocks(50, 901, &blocks);
    assert_eq!(r1.rich_blocks.len(), 2);
    assert_eq!(r1.thinking_text, "Step 2");
    assert!(r1.visible_text.contains("Structured answer"));
    let r_empty = coalescer.apply_rich_blocks(50, 901, &[]);
    assert_eq!(r_empty.rich_blocks.len(), 2, "must not collapse on transient empty blocks");

    // 7. Finalizing on committed message clears active stream
    assert!(coalescer.finalize_on_message(50, 0).is_some());
    assert!(coalescer.get(50, 0).is_none());
}

#[test]
fn topic_manager_enforces_general_invariant_deletion_inference_and_bot_degradation() {
    let mut mgr = TopicManager::new();
    let bot_chat = 8800;

    mgr.register_bot_capabilities(
        bot_chat,
        UserTypeBot {
            has_topics: true,
            allows_users_to_create_topics: true,
            has_topic_sidebar: true,
        },
    );
    assert!(mgr.can_create_topic(bot_chat, false));
    assert!(mgr.has_topic_sidebar(bot_chat, false));

    mgr.upsert_topic(
        bot_chat,
        ForumTopicInfo {
            message_thread_id: GENERAL_TOPIC_ID,
            name: "General".to_string(),
            icon_custom_emoji_id: None,
            is_general: true,
            is_closed: false,
            is_pinned: false,
            is_hidden: false,
            is_deleted: false,
        },
    );
    mgr.upsert_topic(
        bot_chat,
        ForumTopicInfo {
            message_thread_id: 555,
            name: "Release Planning".to_string(),
            icon_custom_emoji_id: None,
            is_general: false,
            is_closed: false,
            is_pinned: true,
            is_hidden: false,
            is_deleted: false,
        },
    );

    // General topic id == 1 cannot be deleted
    assert!(mgr.validate_delete_topic(GENERAL_TOPIC_ID).is_err());

    // updateDeleteMessages deleting [1, 555] infers deletion of 555 but protects General (1)
    let deleted = mgr.apply_deleted_messages(bot_chat, &[GENERAL_TOPIC_ID, 555]);
    assert_eq!(deleted.len(), 1);
    assert_eq!(deleted[0].message_thread_id, 555);
    assert!(deleted[0].is_deleted);
    assert_eq!(mgr.topics_for_chat(bot_chat).len(), 1);
    assert_eq!(mgr.topics_for_chat(bot_chat)[0].message_thread_id, GENERAL_TOPIC_ID);

    // BOT_TOPIC_WRONG_HOME degrades cleanly into flat mode
    let err = TdError::from_tdlib_error(400, "BOT_TOPIC_WRONG_HOME", Some(bot_chat));
    let notice = mgr
        .handle_bot_topic_error(bot_chat, &err)
        .expect("should produce degradation notice");
    assert!(notice.contains("BOT_TOPIC_WRONG_HOME"));
    assert!(mgr.is_degraded_flat_mode(bot_chat));
    assert!(!mgr.can_create_topic(bot_chat, false));
    assert!(!mgr.has_topic_sidebar(bot_chat, false));
}

#[test]
fn review_security_invariants_redacted_debug_root_confinement_and_passcode_persistence() {
    use homies_core::CoreCommand;
    use homies_security::wrap_master_key;
    use serde_json::json;

    // 1. CoreCommand Debug must redact all secrets/passcodes/tokens/prompt values.
    let secret_cmds = [
        CoreCommand::SubmitAuthCode {
            code: "991122".to_string(),
        },
        CoreCommand::SubmitAuthPassword {
            password: "ultra-secret-2fa-password".to_string(),
        },
        CoreCommand::SetPasscode {
            passcode: "enroll-passcode-1234".to_string(),
        },
        CoreCommand::UnlockWithPasscode {
            passcode: "unlock-passcode-5678".to_string(),
        },
        CoreCommand::ConnectAgent {
            agent_id: "meari".to_string(),
            session_token: Some("hermes-session-secret-xyz".to_string()),
        },
        CoreCommand::RespondAgentPrompt {
            agent_id: "meari".to_string(),
            request_id: "srq-9".to_string(),
            result: json!({ "password": "sudo-secret-value" }),
        },
    ];
    for cmd in &secret_cmds {
        let dbg = format!("{cmd:?}");
        assert!(dbg.contains("[REDACTED]"), "expected redaction in {dbg}");
        for forbidden in [
            "991122",
            "ultra-secret-2fa-password",
            "enroll-passcode-1234",
            "unlock-passcode-5678",
            "hermes-session-secret-xyz",
            "sudo-secret-value",
        ] {
            assert!(!dbg.contains(forbidden), "secret leaked in Debug: {dbg}");
        }
    }

    // 2. SecretMediaGuard rejects files outside allowed TDLib roots without deleting them.
    let allowed_dir = tempdir().expect("allowed dir");
    let external_dir = tempdir().expect("external dir");
    let vault =
        MediaVault::open(allowed_dir.path().join("vault"), MasterKey::generate()).expect("vault");
    let guard = SecretMediaGuard::new(vault);
    guard
        .set_allowed_ingest_roots(vec![allowed_dir.path().join("tdlib-files")])
        .expect("set roots");
    fs::create_dir_all(allowed_dir.path().join("tdlib-files")).expect("mkdir");

    let external_file = external_dir.path().join("do_not_shred.txt");
    fs::write(&external_file, b"PRECIOUS-USER-FILE").expect("write external");
    assert!(
        guard
            .ingest_secret_file(77, "bad-media", "text/plain", &external_file)
            .is_err(),
        "must reject plaintext file outside allowed TDLib files directory"
    );
    assert!(
        external_file.exists(),
        "rejected external file must remain intact on disk"
    );
    assert_eq!(
        fs::read(&external_file).expect("read external"),
        b"PRECIOUS-USER-FILE"
    );

    // 3. LocalIndexStore persists passcode wrap across restarts with HMX1+AAD sealing.
    let db_dir = tempdir().expect("db dir");
    let db_path = db_dir.path().join("index.sqlite3");
    let key = MasterKey::generate();
    let wrap = wrap_master_key(&key, "correct-horse-battery").expect("wrap");
    {
        let store = LocalIndexStore::open_at(&db_path, key.clone()).expect("open 1");
        assert!(store.load_passcode_wrap().expect("empty").is_none());
        store.save_passcode_wrap(&wrap).expect("save wrap");
    }
    {
        let reopened = LocalIndexStore::open_at(&db_path, key).expect("open 2");
        let loaded = reopened
            .load_passcode_wrap()
            .expect("load wrap")
            .expect("persisted wrap present");
        assert_eq!(loaded, wrap);
    }
}
