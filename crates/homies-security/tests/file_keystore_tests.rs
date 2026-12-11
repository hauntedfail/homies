//! Integration tests for `FileKeyStore`.

use std::fs;
use std::sync::Barrier;
use std::thread;

use homies_security::{
    delete_account_db_key, ensure_account_db_key, FileKeyStore, KeyStore, KeyStoreBackend,
    SecurityError,
};
use sha2::{Digest, Sha256};
use tempfile::tempdir;

#[test]
fn file_keystore_round_trip_permissions_and_redaction() {
    let temp = tempdir().expect("tempdir");
    let store = FileKeyStore::from_data_dir(temp.path());
    let account = "gateway:alpha";
    let digest = Sha256::digest(account.as_bytes());
    let expected_name = format!("{}.json", hex::encode(digest));
    let entry_path = store.entry_path(account).expect("entry path");
    assert_eq!(entry_path, store.dir_path().join(expected_name));

    // Missing entry returns Ok(None) and does not create files prematurely.
    assert_eq!(store.get_secret(account).expect("get missing"), None);
    assert!(!store.dir_path().exists());

    // Deleting a missing entry succeeds idempotently.
    store.delete_secret(account).expect("idempotent delete");

    // Set and retrieve through both FileKeyStore and KeyStoreBackend::File::open.
    let secret_value = "super-secret-token\n\"12345\"";
    store.set_secret(account, secret_value).expect("set secret");
    let backend_store = KeyStoreBackend::File.open(temp.path());
    let loaded = backend_store
        .get_secret(account)
        .expect("get secret")
        .expect("secret present");
    assert_eq!(loaded.as_str(), secret_value);

    // Stored entry is a standalone JSON string.
    let raw = fs::read_to_string(&entry_path).expect("read entry");
    let parsed: String = serde_json::from_str(&raw).expect("valid JSON string");
    assert_eq!(parsed, secret_value);

    // Debug output must not expose secret values.
    let debug_repr = format!("{store:?}");
    assert!(!debug_repr.contains(secret_value));

    // Verify 0700 directory and 0600 file permissions on Unix.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir_mode = fs::metadata(store.dir_path())
            .expect("dir metadata")
            .permissions()
            .mode()
            & 0o777;
        let file_mode = fs::metadata(&entry_path)
            .expect("file metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "keystore dir must be 0700");
        assert_eq!(file_mode, 0o600, "keystore entry must be 0600");
    }

    // Overwrite updates value.
    store
        .set_secret(account, "rotated-secret-value")
        .expect("overwrite secret");
    let rotated = store
        .get_secret(account)
        .expect("get rotated")
        .expect("rotated present");
    assert_eq!(rotated.as_str(), "rotated-secret-value");

    // Delete removes the entry file and subsequent get returns Ok(None).
    store.delete_secret(account).expect("delete secret");
    assert!(!entry_path.exists());
    assert_eq!(store.get_secret(account).expect("get deleted"), None);

    // Account validation rejects empty, padded, or control-character labels.
    assert!(matches!(
        store.get_secret(""),
        Err(SecurityError::KeyStore(_))
    ));
    assert!(matches!(
        store.get_secret(" padded "),
        Err(SecurityError::KeyStore(_))
    ));
    assert!(matches!(
        store.set_secret("bad\naccount", "v"),
        Err(SecurityError::KeyStore(_))
    ));

    // Database key helpers work seamlessly with FileKeyStore.
    let db_key = ensure_account_db_key(&store, "shell-index").expect("ensure db key");
    let db_key_again = ensure_account_db_key(&store, "shell-index").expect("reload db key");
    assert_eq!(db_key, db_key_again);
    delete_account_db_key(&store, "shell-index").expect("delete db key");
    let db_key_new = ensure_account_db_key(&store, "shell-index").expect("regenerate db key");
    assert_ne!(db_key, db_key_new);
}

#[test]
fn file_keystore_corrupt_json_emits_fixed_error_without_secret_contents() {
    let temp = tempdir().expect("tempdir");
    let store = FileKeyStore::from_data_dir(temp.path());
    let canary = "canary-secret-must-never-leak";

    store
        .set_secret("gateway:corrupt", "initial")
        .expect("seed");
    let entry_path = store.entry_path("gateway:corrupt").expect("entry path");

    fs::write(&entry_path, format!("\"{canary}")).expect("write truncated json");
    let err1 = match store.get_secret("gateway:corrupt") {
        Err(SecurityError::KeyStore(msg)) => msg,
        other => panic!("expected fixed keystore error, got {other:?}"),
    };
    assert!(!err1.contains(canary));

    fs::write(&entry_path, format!("{{\"secret\":\"{canary}\"}}")).expect("write non-string json");
    let err2 = match store.get_secret("gateway:corrupt") {
        Err(SecurityError::KeyStore(msg)) => msg,
        other => panic!("expected fixed keystore error, got {other:?}"),
    };
    assert!(!err2.contains(canary));
    assert_eq!(err1, err2);
}

#[test]
fn file_keystore_concurrent_independent_instances_preserve_distinct_and_contended_accounts() {
    let temp = tempdir().expect("tempdir");
    let barrier = Barrier::new(2);
    thread::scope(|scope| {
        for writer in ["first", "second"] {
            let store = FileKeyStore::from_data_dir(temp.path());
            let barrier = &barrier;
            scope.spawn(move || {
                barrier.wait();
                store.set_secret(writer, writer).unwrap();
                for _ in 0..8 {
                    store.set_secret("contended", writer).unwrap();
                    let value = store.get_secret("contended").unwrap().unwrap();
                    assert!(matches!(value.as_str(), "first" | "second"));
                }
            });
        }
    });

    let store = FileKeyStore::from_data_dir(temp.path());
    for writer in ["first", "second"] {
        assert_eq!(store.get_secret(writer).unwrap().unwrap().as_str(), writer);
    }
    let raw = fs::read(store.entry_path("contended").unwrap()).unwrap();
    let winner: &str = serde_json::from_slice(&raw).unwrap();
    assert!(matches!(winner, "first" | "second"));
    assert_eq!(fs::read_dir(store.dir_path()).unwrap().count(), 3);
}
