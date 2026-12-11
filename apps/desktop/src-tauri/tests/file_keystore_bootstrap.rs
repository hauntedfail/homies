//! Shell-level regression tests for file-backed keystore bootstrap isolation and error propagation.

use std::fs;

use homies_core::{CoreCommand, LocalIndexStore};
use homies_desktop::config::ShellConfig;
use homies_desktop::runtime::{EngineRuntime, RuntimeError};
use homies_security::{
    ensure_account_db_key, FileKeyStore, KeyStoreBackend, MasterKey, SecurityError,
};
use tempfile::tempdir;

#[tokio::test]
async fn file_backend_bootstrap_succeeds_alongside_os_keyed_index_with_encrypted_drafts() {
    let temp = tempdir().expect("tempdir");
    let config = ShellConfig::load_for_data_dir(temp.path());
    config.ensure_directories().expect("ensure directories");

    // Seed an existing OS-keyed index with encrypted drafts using an unrelated master key.
    // This never consults the OS credential manager.
    let os_master_key = MasterKey::generate();
    {
        let os_store = LocalIndexStore::open_at(&config.index_db_path, os_master_key.clone())
            .expect("open OS-keyed index");
        os_store
            .save_draft("conv:os-draft", "draft sealed with OS master key")
            .expect("save encrypted OS draft");
    }

    // Bootstrapping with the injected file backend must succeed without colliding with the
    // OS-keyed index or consulting the OS keystore.
    let runtime = EngineRuntime::bootstrap_with_backend(&config, KeyStoreBackend::File)
        .expect("file-backed bootstrap must succeed alongside OS-keyed index");
    assert_eq!(runtime.mode_label(), "conduit");

    runtime
        .dispatch(CoreCommand::SetConversationDraft {
            conversation_id: "conv:file-draft".to_string(),
            text: "draft sealed with file keystore key".to_string(),
        })
        .await
        .expect("save file-backed draft");
    drop(runtime);

    let file_index_path = config.index_db_path_for_backend(KeyStoreBackend::File);
    assert_eq!(
        file_index_path,
        temp.path().join("keystore").join("index.sqlite3")
    );
    assert!(file_index_path.exists());

    // A second file-backed bootstrap reuses the persisted file key and decrypts its own draft.
    let restarted = EngineRuntime::bootstrap_with_backend(&config, KeyStoreBackend::File)
        .expect("second file-backed bootstrap must decrypt its own index");
    drop(restarted);

    let file_keystore = FileKeyStore::from_data_dir(&config.data_dir);
    let file_key =
        ensure_account_db_key(&file_keystore, "homies-shell-index").expect("load file index key");
    let file_store =
        LocalIndexStore::open_at(file_index_path, file_key).expect("reopen file index");
    assert_eq!(
        file_store
            .load_draft("conv:file-draft")
            .expect("load file draft")
            .as_deref(),
        Some("draft sealed with file keystore key")
    );
    assert_eq!(
        file_store
            .load_draft("conv:os-draft")
            .expect("check os draft absent from file index"),
        None
    );

    // The pre-existing OS-keyed index and its encrypted draft remain completely untouched.
    let os_store =
        LocalIndexStore::open_at(&config.index_db_path, os_master_key).expect("reopen OS index");
    assert_eq!(
        os_store
            .load_draft("conv:os-draft")
            .expect("load OS draft")
            .as_deref(),
        Some("draft sealed with OS master key")
    );
    assert_eq!(
        os_store
            .load_draft("conv:file-draft")
            .expect("check file draft absent from OS index"),
        None
    );
}

#[tokio::test]
async fn simultaneous_first_bootstraps_share_the_index_key() {
    let temp = tempdir().unwrap();
    let config = ShellConfig::load_for_data_dir(temp.path());
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let starts = ["one", "two"].map(|draft| {
        let config = config.clone();
        let barrier = barrier.clone();
        tokio::task::spawn_blocking(move || {
            barrier.wait();
            (
                EngineRuntime::bootstrap_with_backend(&config, KeyStoreBackend::File).unwrap(),
                draft,
            )
        })
    });
    for start in starts {
        let (runtime, draft) = start.await.unwrap();
        runtime
            .dispatch(CoreCommand::SetConversationDraft {
                conversation_id: draft.into(),
                text: draft.into(),
            })
            .await
            .unwrap();
    }
    let key = ensure_account_db_key(
        &FileKeyStore::from_data_dir(temp.path()),
        "homies-shell-index",
    )
    .unwrap();
    let index =
        LocalIndexStore::open_at(config.index_db_path_for_backend(KeyStoreBackend::File), key)
            .unwrap();
    for draft in ["one", "two"] {
        assert_eq!(index.load_draft(draft).unwrap().as_deref(), Some(draft));
    }
}

#[test]
fn file_backend_bootstrap_propagates_keystore_failure_without_ephemeral_fallback() {
    let temp = tempdir().expect("tempdir");
    let config = ShellConfig::load_for_data_dir(temp.path());
    let file_keystore = FileKeyStore::from_data_dir(&config.data_dir);
    let key_entry = file_keystore
        .entry_path("db-key:homies-shell-index")
        .expect("entry path");

    fs::create_dir_all(file_keystore.dir_path()).expect("create keystore dir");
    let canary = "corrupt-shell-secret-canary";
    fs::write(key_entry, format!("\"{canary}")).expect("write corrupt key entry");

    match EngineRuntime::bootstrap_with_backend(&config, KeyStoreBackend::File) {
        Ok(_) => panic!("corrupt file keystore entry must fail bootstrap instead of falling back"),
        Err(RuntimeError::Security(SecurityError::KeyStore(msg))) => {
            assert!(!msg.contains(canary));
        }
        Err(other) => panic!("expected SecurityError::KeyStore, got {other:?}"),
    }
}
