//! Secret key wrappers, keystore trait, OS/file keystore adapters, and in-memory test keystore.
//!
//! Persistent keystore backend selection (including the `HOMIES_KEYSTORE=os|file` override and
//! macOS debug default) lives in [`crate::file_keystore`].

use std::collections::HashMap;
use std::fmt;
use std::sync::Mutex;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::SecurityError;

/// Length in bytes of a symmetric 256-bit master key.
pub const MASTER_KEY_LEN: usize = 32;

/// Service identifier registered with the OS credential manager.
pub const KEYRING_SERVICE: &str = "fail.haunted.homies";

/// Constant-time equality comparison for equal-length byte slices.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&lhs, &rhs) in a.iter().zip(b.iter()) {
        diff |= lhs ^ rhs;
    }
    diff == 0
}

/// Arbitrary-length sensitive byte buffer that zeroizes on drop and redacts Debug output.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct SecretBytes(Vec<u8>);

impl SecretBytes {
    /// Wraps an owned byte vector as secret material.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Clones a byte slice into a zeroizing secret buffer.
    pub fn from_slice(bytes: &[u8]) -> Self {
        Self(bytes.to_vec())
    }

    /// Borrows the underlying raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Returns the number of secret bytes stored.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` when the secret buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Encodes the secret bytes as lowercase hexadecimal inside a zeroizing string.
    pub fn to_hex_zeroizing(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(&self.0))
    }
}

impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl PartialEq for SecretBytes {
    fn eq(&self, other: &Self) -> bool {
        ct_eq(&self.0, &other.0)
    }
}

impl Eq for SecretBytes {}

/// Fixed-size 256-bit symmetric key that zeroizes on drop and redacts Debug output.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey([u8; MASTER_KEY_LEN]);

/// Type alias for callers referring to `SecretKey`.
pub type SecretKey = MasterKey;

impl MasterKey {
    /// Generates a cryptographically random 32-byte key from the OS CSPRNG.
    pub fn generate() -> Self {
        let mut bytes = [0u8; MASTER_KEY_LEN];
        OsRng.fill_bytes(&mut bytes);
        Self(bytes)
    }

    /// Constructs a master key directly from a 32-byte array.
    pub fn from_bytes(bytes: [u8; MASTER_KEY_LEN]) -> Self {
        Self(bytes)
    }

    /// Constructs a master key from a slice, validating that its length is exactly 32 bytes.
    pub fn try_from_slice(slice: &[u8]) -> Result<Self, SecurityError> {
        if slice.len() != MASTER_KEY_LEN {
            return Err(SecurityError::InvalidKeyMaterial(format!(
                "expected {MASTER_KEY_LEN} bytes, got {}",
                slice.len()
            )));
        }
        let mut bytes = [0u8; MASTER_KEY_LEN];
        bytes.copy_from_slice(slice);
        Ok(Self(bytes))
    }

    /// Borrows the raw 32-byte key array.
    pub fn as_bytes(&self) -> &[u8; MASTER_KEY_LEN] {
        &self.0
    }

    /// Encodes the key as lowercase hexadecimal inside a zeroizing string.
    pub fn to_hex_zeroizing(&self) -> Zeroizing<String> {
        Zeroizing::new(hex::encode(self.0))
    }

    /// Encodes the key as standard Base64 inside a zeroizing string.
    pub fn to_base64_zeroizing(&self) -> Zeroizing<String> {
        Zeroizing::new(BASE64_STANDARD.encode(self.0))
    }

    /// Decodes a standard Base64 string into a 32-byte master key.
    pub fn from_base64(encoded: &str) -> Result<Self, SecurityError> {
        let decoded =
            Zeroizing::new(BASE64_STANDARD.decode(encoded.trim()).map_err(|err| {
                SecurityError::InvalidKeyMaterial(format!("invalid base64: {err}"))
            })?);
        Self::try_from_slice(&decoded)
    }
}

impl fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl PartialEq for MasterKey {
    fn eq(&self, other: &Self) -> bool {
        ct_eq(&self.0, &other.0)
    }
}

impl Eq for MasterKey {}

/// Persistent secret storage abstraction implemented by OS keychains and offline mocks.
pub trait KeyStore: Send + Sync {
    /// Retrieves a stored secret for `account`, returning `Ok(None)` when absent.
    fn get_secret(&self, account: &str) -> Result<Option<Zeroizing<String>>, SecurityError>;

    /// Stores or replaces a secret for `account`.
    fn set_secret(&self, account: &str, secret: &str) -> Result<(), SecurityError>;

    /// Deletes any stored secret for `account`. Missing entries succeed idempotently.
    fn delete_secret(&self, account: &str) -> Result<(), SecurityError>;
}

pub(crate) fn validate_account_label(account: &str) -> Result<&str, SecurityError> {
    let trimmed = account.trim();
    if trimmed.is_empty() {
        return Err(SecurityError::KeyStore(
            "account identifier must not be empty".to_string(),
        ));
    }
    if trimmed != account || trimmed.chars().any(char::is_control) {
        return Err(SecurityError::KeyStore(
            "account identifier contains invalid whitespace or control characters".to_string(),
        ));
    }
    Ok(trimmed)
}

/// Native OS keystore backed by Windows Credential Manager, macOS Keychain, or Linux Secret Service.
#[derive(Clone, Debug)]
pub struct OsKeyStore {
    service: String,
}

impl Default for OsKeyStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OsKeyStore {
    /// Creates an OS keystore bound to the default Homies service name.
    pub fn new() -> Self {
        Self {
            service: KEYRING_SERVICE.to_string(),
        }
    }

    /// Creates an OS keystore with a custom service namespace.
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    /// Returns the configured service identifier.
    pub fn service(&self) -> &str {
        &self.service
    }
}

#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
impl KeyStore for OsKeyStore {
    fn get_secret(&self, account: &str) -> Result<Option<Zeroizing<String>>, SecurityError> {
        let account = validate_account_label(account)?;
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|err| SecurityError::KeyStore(err.to_string()))?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(SecurityError::KeyStore(err.to_string())),
        }
    }

    fn set_secret(&self, account: &str, secret: &str) -> Result<(), SecurityError> {
        let account = validate_account_label(account)?;
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|err| SecurityError::KeyStore(err.to_string()))?;
        entry
            .set_password(secret)
            .map_err(|err| SecurityError::KeyStore(err.to_string()))
    }

    fn delete_secret(&self, account: &str) -> Result<(), SecurityError> {
        let account = validate_account_label(account)?;
        let entry = keyring::Entry::new(&self.service, account)
            .map_err(|err| SecurityError::KeyStore(err.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(SecurityError::KeyStore(err.to_string())),
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
impl KeyStore for OsKeyStore {
    fn get_secret(&self, _account: &str) -> Result<Option<Zeroizing<String>>, SecurityError> {
        Err(SecurityError::KeyStore(
            "OS keystore is not supported on this target platform".to_string(),
        ))
    }

    fn set_secret(&self, _account: &str, _secret: &str) -> Result<(), SecurityError> {
        Err(SecurityError::KeyStore(
            "OS keystore is not supported on this target platform".to_string(),
        ))
    }

    fn delete_secret(&self, _account: &str) -> Result<(), SecurityError> {
        Err(SecurityError::KeyStore(
            "OS keystore is not supported on this target platform".to_string(),
        ))
    }
}

/// Thread-safe in-memory keystore for deterministic offline tests.
#[derive(Default)]
pub struct MemoryKeyStore {
    entries: Mutex<HashMap<String, Zeroizing<String>>>,
}

impl MemoryKeyStore {
    /// Creates an empty in-memory keystore.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of stored entries.
    pub fn len(&self) -> usize {
        self.entries.lock().map(|guard| guard.len()).unwrap_or(0)
    }

    /// Returns `true` when no secrets are stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Removes and zeroizes all entries from memory.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }
}

impl fmt::Debug for MemoryKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryKeyStore")
            .field("entry_count", &self.len())
            .finish()
    }
}

impl KeyStore for MemoryKeyStore {
    fn get_secret(&self, account: &str) -> Result<Option<Zeroizing<String>>, SecurityError> {
        let account = validate_account_label(account)?;
        let guard = self.entries.lock().map_err(|_| {
            SecurityError::KeyStore("in-memory keystore mutex poisoned".to_string())
        })?;
        Ok(guard.get(account).cloned())
    }

    fn set_secret(&self, account: &str, secret: &str) -> Result<(), SecurityError> {
        let account = validate_account_label(account)?;
        let mut guard = self.entries.lock().map_err(|_| {
            SecurityError::KeyStore("in-memory keystore mutex poisoned".to_string())
        })?;
        guard.insert(account.to_string(), Zeroizing::new(secret.to_string()));
        Ok(())
    }

    fn delete_secret(&self, account: &str) -> Result<(), SecurityError> {
        let account = validate_account_label(account)?;
        let mut guard = self.entries.lock().map_err(|_| {
            SecurityError::KeyStore("in-memory keystore mutex poisoned".to_string())
        })?;
        guard.remove(account);
        Ok(())
    }
}

fn db_key_entry_name(account_id: &str) -> Result<String, SecurityError> {
    let account_id = validate_account_label(account_id)?;
    Ok(format!("db-key:{account_id}"))
}

/// Loads an account's 32-byte database encryption key, generating and persisting one if absent.
pub fn ensure_account_db_key(
    store: &dyn KeyStore,
    account_id: &str,
) -> Result<MasterKey, SecurityError> {
    let entry_name = db_key_entry_name(account_id)?;
    if let Some(encoded) = store.get_secret(&entry_name)? {
        return MasterKey::from_base64(&encoded);
    }

    let key = MasterKey::generate();
    let encoded = key.to_base64_zeroizing();
    store.set_secret(&entry_name, &encoded)?;
    Ok(key)
}

/// Deletes an account's database encryption key from the keystore.
pub fn delete_account_db_key(store: &dyn KeyStore, account_id: &str) -> Result<(), SecurityError> {
    let entry_name = db_key_entry_name(account_id)?;
    store.delete_secret(&entry_name)
}

#[cfg(test)]
mod tests {
    use super::ct_eq;

    #[test]
    fn constant_time_eq_checks_length_and_contents() {
        assert!(ct_eq(b"alpha", b"alpha"));
        assert!(!ct_eq(b"alpha", b"alphb"));
        assert!(!ct_eq(b"alpha", b"alph"));
        assert!(ct_eq(b"", b""));
    }
}
