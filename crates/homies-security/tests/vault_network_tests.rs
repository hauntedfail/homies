//! Integration tests for MediaVault, HMX1 column sealing, secure wipe, proxy validation, and privacy audit.

use std::collections::BTreeMap;
use std::fs;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use homies_security::{
    open_column, seal_column, secure_delete_file, MasterKey, MediaVault, NetworkPolicy,
    PrivacyAudit, ProxyConfig, ProxyKind, SecurityError, VaultEntry, HMX1_MAGIC,
    REQUIRED_PRIVACY_OPTIONS,
};
use tempfile::tempdir;

#[test]
fn hmx1_column_seal_and_open_enforce_aad_and_integrity() {
    let key = MasterKey::generate();
    let other_key = MasterKey::generate();
    let aad = b"homies:sqlite:v1:messages:42:text";
    let plaintext = b"Secret chat payload with zero telemetry";

    let blob = seal_column(&key, aad, plaintext).expect("seal column");
    assert_eq!(&blob[..4], HMX1_MAGIC);

    let blob2 = seal_column(&key, aad, plaintext).expect("seal column again");
    assert_ne!(blob, blob2);

    let opened = open_column(&key, aad, &blob).expect("open column");
    assert_eq!(opened, plaintext);

    let empty_blob = seal_column(&key, aad, b"").expect("seal empty");
    assert_eq!(open_column(&key, aad, &empty_blob).unwrap(), b"");

    assert!(matches!(
        open_column(&other_key, aad, &blob),
        Err(SecurityError::Decryption(_))
    ));
    assert!(matches!(
        open_column(&key, b"homies:sqlite:v1:messages:43:text", &blob),
        Err(SecurityError::Decryption(_))
    ));

    let mut tampered = blob.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    assert!(matches!(
        open_column(&key, aad, &tampered),
        Err(SecurityError::Decryption(_))
    ));

    let mut bad_magic = blob;
    bad_magic[0] = b'X';
    assert!(matches!(
        open_column(&key, aad, &bad_magic),
        Err(SecurityError::InvalidEnvelope(_))
    ));

    assert!(matches!(
        open_column(&key, aad, b"HMX1short"),
        Err(SecurityError::InvalidEnvelope(_))
    ));
}

#[test]
fn media_vault_ingest_shred_tamper_aad_and_purge_all() {
    let dir = tempdir().expect("temp dir");
    let vault_dir = dir.path().join("vault");
    let key = MasterKey::generate();
    let vault = MediaVault::open(&vault_dir, key).expect("open vault");

    assert!(format!("{vault:?}").contains("[REDACTED]"));

    let plaintext_path = dir.path().join("tdlib-secret-photo.bin");
    let mut original = vec![0x5Au8; 96 * 1024];
    original[..18].copy_from_slice(b"SECRET_PHOTO_BYTES");
    fs::write(&plaintext_path, &original).expect("write temp plaintext");

    let entry = vault
        .ingest_and_shred_plaintext("../secret/chat:42/photo-1", "image/jpeg", &plaintext_path)
        .expect("ingest and shred");

    assert!(!plaintext_path.exists());
    assert!(entry.blob_path.starts_with(vault.root_dir()));
    assert!(entry.blob_path.exists());

    let disk_bytes = fs::read(&entry.blob_path).expect("read encrypted blob");
    assert_eq!(&disk_bytes[..4], HMX1_MAGIC);
    assert!(!disk_bytes
        .windows(b"SECRET_PHOTO_BYTES".len())
        .any(|w| w == b"SECRET_PHOTO_BYTES"));

    let decrypted = vault.read_decrypted(&entry).expect("decrypt media");
    assert_eq!(decrypted.as_slice(), original.as_slice());

    let mut wrong_mime = entry.clone();
    wrong_mime.mime_type = "image/png".to_string();
    assert!(matches!(
        vault.read_decrypted(&wrong_mime),
        Err(SecurityError::Decryption(_))
    ));

    let mut wrong_id = entry.clone();
    wrong_id.media_id = "other-id".to_string();
    assert!(matches!(
        vault.read_decrypted(&wrong_id),
        Err(SecurityError::Decryption(_))
    ));

    let other_vault = MediaVault::open(&vault_dir, MasterKey::generate()).expect("open other");
    assert!(matches!(
        other_vault.read_decrypted(&entry),
        Err(SecurityError::Decryption(_))
    ));

    let outside_file = dir.path().join("outside-vault.txt");
    fs::write(&outside_file, b"do not touch").expect("write outside file");
    let escape_entry = VaultEntry {
        media_id: "escape".to_string(),
        mime_type: "text/plain".to_string(),
        blob_path: outside_file.clone(),
        plaintext_len: 12,
    };
    assert!(matches!(
        vault.read_decrypted(&escape_entry),
        Err(SecurityError::InvalidEnvelope(_))
    ));
    assert!(matches!(
        vault.delete_entry(&escape_entry),
        Err(SecurityError::InvalidEnvelope(_))
    ));
    assert!(outside_file.exists());

    let mut mutated = disk_bytes;
    let idx = mutated.len() - 5;
    mutated[idx] ^= 0x80;
    fs::write(&entry.blob_path, &mutated).expect("tamper blob");
    assert!(matches!(
        vault.read_decrypted(&entry),
        Err(SecurityError::Decryption(_))
    ));

    let entry2 = vault
        .seal_bytes("media-2", "application/octet-stream", b"second-blob")
        .expect("seal second");
    let entry3 = vault
        .seal_bytes("media-3", "video/mp4", b"third-blob")
        .expect("seal third");

    vault.delete_entry(&entry).expect("delete first");
    assert!(!entry.blob_path.exists());
    vault.delete_entry(&entry).expect("idempotent delete");

    let wiped = vault.wipe_all().expect("wipe all vault entries");
    assert_eq!(wiped, 2);
    assert!(!entry2.blob_path.exists());
    assert!(!entry3.blob_path.exists());
    assert_eq!(vault.purge_all().expect("purge empty"), 0);

    assert!(matches!(
        secure_delete_file(vault.root_dir()),
        Err(SecurityError::Wipe(_))
    ));
    assert!(matches!(
        secure_delete_file(&dir.path().join("does-not-exist.bin")),
        Err(SecurityError::Wipe(_))
    ));
}

#[test]
fn proxy_validation_redaction_and_network_policy_kill_switch() {
    let mut policy = NetworkPolicy::default();
    assert!(!policy.kill_switch_enabled);
    assert!(!policy.auto_download_media);
    assert!(!policy.auto_download_secret_media);
    assert!(policy.allows_network());
    assert!(policy.active_proxy().is_none());

    let socks = ProxyConfig {
        server: "127.0.0.1".to_string(),
        port: 1080,
        kind: ProxyKind::Socks5 {
            username: Some("alice".to_string()),
            password: Some("super-secret-proxy-pass".to_string()),
        },
        enabled: true,
    };
    socks.validate().expect("valid socks5");
    let dbg_socks = format!("{socks:?}");
    assert!(!dbg_socks.contains("super-secret-proxy-pass"));
    assert!(dbg_socks.contains("[REDACTED]"));

    policy.set_proxy(Some(socks)).expect("set valid proxy");
    assert!(policy.active_proxy().is_some());

    policy.set_kill_switch(true);
    assert!(!policy.allows_network());
    assert!(policy.active_proxy().is_none());

    let http = ProxyConfig {
        server: "proxy.example.net".to_string(),
        port: 8080,
        kind: ProxyKind::Http {
            username: None,
            password: None,
            http_only: true,
        },
        enabled: true,
    };
    http.validate().expect("valid http");

    let hex_16 = "0123456789abcdef0123456789abcdef".to_string();
    let hex_dd = format!("dd{hex_16}");
    let hex_ee = format!("ee{hex_16}{}", hex::encode("example.com"));
    let mut ee_bytes = vec![0xee];
    ee_bytes.extend_from_slice(&[0x42u8; 16]);
    ee_bytes.extend_from_slice(b"cdn.example.org");
    let b64_ee = URL_SAFE_NO_PAD.encode(&ee_bytes);

    for secret in [hex_16, hex_dd, hex_ee, b64_ee] {
        let cfg = ProxyConfig {
            server: "mtproxy.example.net".to_string(),
            port: 443,
            kind: ProxyKind::MtProto {
                secret: secret.clone(),
            },
            enabled: true,
        };
        cfg.validate().expect("valid mtproto secret");
        assert!(!format!("{cfg:?}").contains(&secret));
    }

    let bad_configs = [
        ProxyConfig {
            server: "".to_string(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: None,
                password: None,
            },
            enabled: true,
        },
        ProxyConfig {
            server: "socks5://127.0.0.1".to_string(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: None,
                password: None,
            },
            enabled: true,
        },
        ProxyConfig {
            server: "127.0.0.1 ".to_string(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: None,
                password: None,
            },
            enabled: true,
        },
        ProxyConfig {
            server: "127.0.0.1".to_string(),
            port: 0,
            kind: ProxyKind::Socks5 {
                username: None,
                password: None,
            },
            enabled: true,
        },
        ProxyConfig {
            server: "127.0.0.1".to_string(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: None,
                password: Some("orphan-pass".to_string()),
            },
            enabled: true,
        },
        ProxyConfig {
            server: "mtproxy.example.net".to_string(),
            port: 443,
            kind: ProxyKind::MtProto {
                secret: "not-a-secret!!".to_string(),
            },
            enabled: true,
        },
        ProxyConfig {
            server: "mtproxy.example.net".to_string(),
            port: 443,
            kind: ProxyKind::MtProto {
                secret: "aa0123456789abcdef0123456789abcdef".to_string(),
            },
            enabled: true,
        },
        ProxyConfig {
            server: "mtproxy.example.net".to_string(),
            port: 443,
            kind: ProxyKind::MtProto {
                secret: "0123456789abcdef 0123456789abcdef".to_string(),
            },
            enabled: true,
        },
    ];

    for bad in bad_configs {
        assert!(
            matches!(bad.validate(), Err(SecurityError::InvalidProxy(_))),
            "expected InvalidProxy for {bad:?}"
        );
    }
}

#[test]
fn privacy_audit_enforces_zero_telemetry_invariants() {
    let policy = NetworkPolicy::default();
    let mut options: BTreeMap<String, bool> = REQUIRED_PRIVACY_OPTIONS
        .iter()
        .map(|&name| (name.to_string(), true))
        .collect();

    let report = PrivacyAudit::audit_startup(&policy, &options).expect("startup audit passes");
    assert!(report.zero_telemetry_verified);
    assert!(report.secret_media_protected);
    assert!(!report.kill_switch_active);
    assert!(!report.proxy_active);

    options.insert("disable_network_statistics".to_string(), false);
    assert!(matches!(
        PrivacyAudit::audit_startup(&policy, &options),
        Err(SecurityError::PrivacyViolation(_))
    ));

    options.remove("disable_network_statistics");
    assert!(matches!(
        PrivacyAudit::audit_startup(&policy, &options),
        Err(SecurityError::PrivacyViolation(_))
    ));

    options.insert("disable_network_statistics".to_string(), true);
    let unsafe_policy = NetworkPolicy {
        auto_download_secret_media: true,
        ..NetworkPolicy::default()
    };
    assert!(matches!(
        PrivacyAudit::audit_startup(&unsafe_policy, &options),
        Err(SecurityError::PrivacyViolation(_))
    ));

    PrivacyAudit::verify_outbound_method("setOption").expect("setOption allowed");
    PrivacyAudit::verify_outbound_method("addProxy").expect("addProxy allowed");
    let forbidden_method = format!("{}{}", "save", "ApplicationLogEvent");
    assert!(matches!(
        PrivacyAudit::verify_outbound_method(&forbidden_method),
        Err(SecurityError::PrivacyViolation(_))
    ));
    assert!(matches!(
        PrivacyAudit::verify_outbound_method("addLogMessage"),
        Err(SecurityError::PrivacyViolation(_))
    ));
}
