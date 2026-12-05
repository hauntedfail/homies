//! Integration tests for keys, OS/memory keystores, and Argon2id passcode key wrapping.

use std::sync::Arc;
use std::thread;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use homies_security::{
    delete_account_db_key, ensure_account_db_key, unwrap_master_key, wrap_master_key, Argon2Params,
    DerivedWrap, KeyStore, MasterKey, MemoryKeyStore, OsKeyStore, PasscodeKdf, SecretBytes,
    SecretKey, SecurityError, KEYRING_SERVICE, MIN_PASSCODE_LEN,
};
use zeroize::Zeroize;

#[test]
fn master_key_and_secret_bytes_redact_debug_and_zeroize() {
    let raw = [0xABu8; 32];
    let mut key: SecretKey = MasterKey::from_bytes(raw);
    let hex_value = key.to_hex_zeroizing();

    let dbg_key = format!("{key:?}");
    assert_eq!(dbg_key, "[REDACTED]");
    assert!(!dbg_key.contains(hex_value.as_str()));

    key.zeroize();
    assert_eq!(key.as_bytes(), &[0u8; 32]);

    let mut secret = SecretBytes::from_slice(b"sensitive-buffer-bytes");
    assert_eq!(secret.len(), 22);
    assert!(!secret.is_empty());
    assert_eq!(format!("{secret:?}"), "[REDACTED]");
    assert_eq!(
        secret.to_hex_zeroizing().as_str(),
        hex::encode(b"sensitive-buffer-bytes")
    );
    secret.zeroize();
    assert!(secret.is_empty());
}

#[test]
fn master_key_generation_and_encoding_round_trip() {
    let k1 = MasterKey::generate();
    let k2 = MasterKey::generate();
    assert_ne!(k1, k2);
    assert_ne!(k1.as_bytes(), &[0u8; 32]);

    let encoded = k1.to_base64_zeroizing();
    let decoded = MasterKey::from_base64(&encoded).expect("valid base64 key");
    assert_eq!(k1, decoded);

    assert!(matches!(
        MasterKey::try_from_slice(&[1u8; 16]),
        Err(SecurityError::InvalidKeyMaterial(_))
    ));
    assert!(matches!(
        MasterKey::from_base64("not-valid-base64!!!"),
        Err(SecurityError::InvalidKeyMaterial(_))
    ));
}

#[test]
fn memory_keystore_and_ensure_account_db_key_work_deterministically() {
    let store = Arc::new(MemoryKeyStore::new());
    assert!(store.is_empty());

    let k1 = ensure_account_db_key(store.as_ref(), "acct-1").expect("create key");
    let k1_again = ensure_account_db_key(store.as_ref(), "acct-1").expect("reload key");
    let k2 = ensure_account_db_key(store.as_ref(), "acct-2").expect("second account key");

    assert_eq!(k1, k1_again);
    assert_ne!(k1, k2);
    assert_eq!(store.len(), 2);

    let dbg_store = format!("{store:?}");
    assert!(dbg_store.contains("entry_count: 2"));
    assert!(!dbg_store.contains(k1.to_base64_zeroizing().as_str()));

    let handles: Vec<_> = (0..4)
        .map(|_| {
            let store_clone = Arc::clone(&store);
            let expected = k1.clone();
            thread::spawn(move || {
                let loaded = ensure_account_db_key(store_clone.as_ref(), "acct-1").unwrap();
                assert_eq!(loaded, expected);
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }

    delete_account_db_key(store.as_ref(), "acct-1").expect("delete key");
    let k1_rotated = ensure_account_db_key(store.as_ref(), "acct-1").expect("regenerate");
    assert_ne!(k1, k1_rotated);

    assert!(matches!(
        ensure_account_db_key(store.as_ref(), "   "),
        Err(SecurityError::KeyStore(_))
    ));

    store.set_secret("db-key:broken", "not-32-bytes").unwrap();
    assert!(matches!(
        ensure_account_db_key(store.as_ref(), "broken"),
        Err(SecurityError::InvalidKeyMaterial(_))
    ));

    store.clear();
    assert!(store.is_empty());
}

#[test]
fn os_keystore_defaults_and_validation() {
    let os_store = OsKeyStore::new();
    assert_eq!(os_store.service(), KEYRING_SERVICE);
    assert_eq!(os_store.service(), "fail.haunted.homies");

    let custom = OsKeyStore::with_service("fail.haunted.homies.test");
    assert_eq!(custom.service(), "fail.haunted.homies.test");

    assert!(matches!(
        os_store.get_secret(""),
        Err(SecurityError::KeyStore(_))
    ));
    assert!(matches!(
        os_store.set_secret("bad\naccount", "v"),
        Err(SecurityError::KeyStore(_))
    ));
}

#[test]
fn argon2id_kdf_rejects_weak_passcodes_and_derives_deterministically() {
    let fast_kdf = PasscodeKdf::new(Argon2Params {
        memory_kib: 1024,
        iterations: 1,
        parallelism: 1,
    })
    .expect("valid params");

    let salt_a = [0x11u8; 16];
    let salt_b = [0x22u8; 16];

    for bad in ["", "       ", "        ", "short7!", "1234567"] {
        assert!(
            matches!(
                fast_kdf.derive_key(bad, &salt_a),
                Err(SecurityError::WeakPasscode {
                    min_len: MIN_PASSCODE_LEN
                })
            ),
            "expected WeakPasscode for '{bad}'"
        );
    }

    assert!(matches!(
        fast_kdf.derive_key("valid-passphrase", &[0u8; 8]),
        Err(SecurityError::Kdf(_))
    ));

    let d1 = fast_kdf
        .derive_key("correct horse battery staple", &salt_a)
        .expect("derive 1");
    let d2 = fast_kdf
        .derive_key("correct horse battery staple", &salt_a)
        .expect("derive 2");
    let d3 = fast_kdf
        .derive_key("correct horse battery staple", &salt_b)
        .expect("derive different salt");
    let d4 = fast_kdf
        .derive_key("another valid passphrase", &salt_a)
        .expect("derive different passcode");

    assert_eq!(d1, d2);
    assert_ne!(d1, d3);
    assert_ne!(d1, d4);
}

#[test]
fn wrap_and_unwrap_master_key_round_trip_and_tamper_detection() {
    let master = MasterKey::generate();
    let passcode = "blue-green-passphrase-2026";

    let wrapped = wrap_master_key(&master, passcode).expect("wrap with defaults");
    let wrapped_second = wrap_master_key(&master, passcode).expect("second wrap");
    assert_ne!(wrapped.salt_b64, wrapped_second.salt_b64);
    assert_ne!(wrapped.nonce_b64, wrapped_second.nonce_b64);
    assert_ne!(wrapped.ciphertext_b64, wrapped_second.ciphertext_b64);

    let json = serde_json::to_string(&wrapped).expect("serialize DerivedWrap");
    let parsed: DerivedWrap = serde_json::from_str(&json).expect("deserialize DerivedWrap");
    let recovered = unwrap_master_key(&parsed, passcode).expect("unwrap master key");
    assert_eq!(master, recovered);

    assert!(matches!(
        unwrap_master_key(&parsed, "wrong-passphrase-2026"),
        Err(SecurityError::Decryption(_))
    ));

    let mut ct = STANDARD.decode(&parsed.ciphertext_b64).unwrap();
    ct[0] ^= 0xFF;
    let mut tampered = parsed.clone();
    tampered.ciphertext_b64 = STANDARD.encode(ct);
    assert!(matches!(
        unwrap_master_key(&tampered, passcode),
        Err(SecurityError::Decryption(_))
    ));

    let mut nonce = STANDARD.decode(&parsed.nonce_b64).unwrap();
    nonce[0] ^= 0x01;
    let mut tampered_nonce = parsed.clone();
    tampered_nonce.nonce_b64 = STANDARD.encode(nonce);
    assert!(matches!(
        unwrap_master_key(&tampered_nonce, passcode),
        Err(SecurityError::Decryption(_))
    ));

    let mut salt = STANDARD.decode(&parsed.salt_b64).unwrap();
    salt[0] ^= 0x01;
    let mut tampered_salt = parsed.clone();
    tampered_salt.salt_b64 = STANDARD.encode(salt);
    assert!(matches!(
        unwrap_master_key(&tampered_salt, passcode),
        Err(SecurityError::Decryption(_))
    ));

    let mut bad_ver = parsed.clone();
    bad_ver.version = 99;
    assert!(matches!(
        unwrap_master_key(&bad_ver, passcode),
        Err(SecurityError::InvalidEnvelope(_))
    ));

    let mut bad_params = parsed;
    bad_params.params.memory_kib = 0;
    assert!(matches!(
        unwrap_master_key(&bad_params, passcode),
        Err(SecurityError::Kdf(_))
    ));
}
