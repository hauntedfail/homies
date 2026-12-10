//! Offline unit and integration tests for encrypted SQLite index, HMX1 tamper detection,
//! corruption salvage, and CoreCommand Debug secret redaction.

use std::fs;

use homies_core::{ConversationPref, CoreCommand, CoreError, LocalIndexStore};
use homies_hermes::AgentEndpoint;
use homies_security::{MasterKey, SecurityError};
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

    let secret_draft_body = "Meet at pier 7 with launch codes 481516";
    let secret_draft_body_2 = "Secondary draft body 992211";
    let secret_agent_url = "https://hermes-private-node.internal.example:8443";

    store
        .save_conversation_pref(&ConversationPref {
            conversation_id: "room:secret-council".to_string(),
            is_pinned: true,
            is_archived: false,
        })
        .expect("save pref");

    store
        .save_draft("room:secret-council", secret_draft_body)
        .expect("save draft 1");
    store
        .save_draft("dm:m1n1:sess-2", secret_draft_body_2)
        .expect("save draft 2");

    store
        .save_agent_endpoint(
            &AgentEndpoint::new("agent-alpha", "Private Hermes Node", secret_agent_url)
                .with_profile("ops")
                .with_role_tag("coordinator"),
        )
        .expect("save agent");

    store.checkpoint().expect("checkpoint wal");

    let prefs = store.load_conversation_prefs().expect("load prefs");
    assert!(prefs["room:secret-council"].is_pinned);

    let draft = store
        .load_draft("room:secret-council")
        .expect("load draft")
        .expect("draft present");
    assert_eq!(draft, secret_draft_body);

    let agents = store.load_agent_endpoints().expect("load agents");
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0].base_http_url, secret_agent_url);

    drop(store);

    // Inspect raw on-disk SQLite bytes: zero plaintext leakage.
    let mut disk_bytes = fs::read(&db_path).expect("read raw sqlite file");
    let wal_path = dir.path().join("homies_index.sqlite3-wal");
    if wal_path.exists() {
        disk_bytes.extend_from_slice(&fs::read(&wal_path).expect("read wal"));
    }
    for forbidden in [
        secret_draft_body,
        secret_draft_body_2,
        secret_agent_url,
        "Private Hermes Node",
    ] {
        assert!(
            !disk_bytes
                .windows(forbidden.len())
                .any(|w| w == forbidden.as_bytes()),
            "raw SQLite disk bytes leaked plaintext '{forbidden}'"
        );
    }

    // Tamper test 1: swap valid HMX1 blob from draft 1 into draft 2 (AAD mismatch must fail).
    {
        let raw_conn = Connection::open(&db_path).expect("raw open");
        let blob_1: Vec<u8> = raw_conn
            .query_row(
                "SELECT payload_hmx1 FROM conversation_drafts WHERE conversation_id = 'room:secret-council'",
                [],
                |row| row.get(0),
            )
            .expect("select blob 1");
        assert!(blob_1.starts_with(b"HMX1"));
        raw_conn
            .execute(
                "UPDATE conversation_drafts SET payload_hmx1 = ?1 WHERE conversation_id = 'dm:m1n1:sess-2'",
                [&blob_1],
            )
            .expect("swap blob");
    }

    let reopened = LocalIndexStore::open_at(&db_path, key.clone()).expect("reopen");
    let err = reopened
        .load_draft("dm:m1n1:sess-2")
        .expect_err("AAD mismatch must reject swapped row ciphertext");
    assert!(matches!(
        err,
        CoreError::Security(SecurityError::Decryption(_))
    ));

    // Tamper test 2: bit-flip a ciphertext byte in conversation_drafts.
    drop(reopened);
    {
        let raw_conn = Connection::open(&db_path).expect("raw open");
        let mut draft_blob: Vec<u8> = raw_conn
            .query_row(
                "SELECT payload_hmx1 FROM conversation_drafts WHERE conversation_id = 'room:secret-council'",
                [],
                |row| row.get(0),
            )
            .expect("select draft blob");
        let last = draft_blob.len() - 1;
        draft_blob[last] ^= 0xFF;
        raw_conn
            .execute(
                "UPDATE conversation_drafts SET payload_hmx1 = ?1 WHERE conversation_id = 'room:secret-council'",
                [&draft_blob],
            )
            .expect("corrupt draft blob");
    }

    let reopened2 = LocalIndexStore::open_at(&db_path, key).expect("reopen 2");
    let draft_err = reopened2
        .load_draft("room:secret-council")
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

    fs::write(
        &db_path,
        b"NOT-A-VALID-SQLITE-HEADER-CORRUPTED-BYTES-00000000",
    )
    .expect("write garbage");

    let key = MasterKey::generate();
    let salvaged = LocalIndexStore::open_at(&db_path, key).expect("salvage corrupt db");
    assert!(salvaged.salvaged_from_corruption());

    salvaged
        .save_draft("room:recovered", "fresh draft after salvage")
        .expect("write after salvage");
    assert_eq!(
        salvaged.load_draft("room:recovered").expect("read draft"),
        Some("fresh draft after salvage".to_string())
    );
}

#[test]
fn core_command_debug_redacts_secrets_and_passcodes() {
    let cmds = [
        CoreCommand::SetPasscode {
            passcode: "enroll-passcode-1234".to_string(),
        },
        CoreCommand::UnlockWithPasscode {
            passcode: "unlock-passcode-5678".to_string(),
        },
        CoreCommand::RegisterGateway {
            endpoint: AgentEndpoint::new("m1n1", "M1N1", "https://m1n1.ts.net"),
            secret: "top-secret-password-999".to_string(),
            cf_access_client_secret: Some("cf-secret-888".to_string()),
        },
        CoreCommand::ImportConduitUri {
            uri: "conduit://connect?url=https://m1n1.ts.net&username=vvx&password=uri-secret-777"
                .to_string(),
            gateway_id: None,
            display_name: None,
        },
        CoreCommand::RespondWaiting {
            item_id: "direct:m1n1:req-1".to_string(),
            choice: "answer".to_string(),
            answer_text: Some("secret-sudo-pw-666".to_string()),
        },
    ];

    for cmd in &cmds {
        let dbg = format!("{cmd:?}");
        assert!(dbg.contains("[REDACTED]"), "expected redaction in {dbg}");
        for forbidden in [
            "enroll-passcode-1234",
            "unlock-passcode-5678",
            "top-secret-password-999",
            "cf-secret-888",
            "uri-secret-777",
            "secret-sudo-pw-666",
        ] {
            assert!(!dbg.contains(forbidden), "Debug leaked '{forbidden}'");
        }
    }
}
