//! End-to-End Encrypted Secret Chat key-fingerprint derivation and `MediaVault` shredding guard.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use homies_security::{MediaVault, VaultEntry};
use sha2::{Digest, Sha256};

use crate::dto::SecretChatFingerprint;
use crate::error::{CoreError, CoreResult};

/// Mandatory single-device E2EE notice surfaced for every Secret Chat.
pub const SINGLE_DEVICE_NOTICE: &str = "End-to-End Encrypted Secret Chat: messages and media are bound exclusively to this single device and are never synced to Telegram cloud.";

/// Computes a deterministic uppercase grouped-hex fingerprint and 4x4 visual grid (`0..=3`)
/// from raw `key_hash` bytes.
///
/// When `key_hash` is shorter than 16 bytes, SHA-256 of `key_hash` is used so the 4x4 visual
/// grid and grouped hex digest always contain at least 16 deterministic bytes.
pub fn compute_fingerprint(key_hash: &[u8]) -> SecretChatFingerprint {
    let effective: Vec<u8> = if key_hash.len() >= 16 {
        key_hash.to_vec()
    } else {
        Sha256::digest(key_hash).to_vec()
    };

    let upper_hex = hex::encode_upper(&effective);
    let hex_grouped = upper_hex
        .as_bytes()
        .chunks(4)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(" ");

    let mut grid_4x4 = [[0u8; 4]; 4];
    for (idx, &byte) in effective.iter().take(16).enumerate() {
        grid_4x4[idx / 4][idx % 4] = byte & 0x03;
    }

    SecretChatFingerprint {
        hex_grouped,
        grid_4x4,
        key_byte_len: effective.len(),
        single_device_notice: SINGLE_DEVICE_NOTICE.to_string(),
    }
}

/// Decodes a TDLib Secret Chat `key_hash` string (base64 or hex, falling back to UTF-8 bytes)
/// and computes its [`SecretChatFingerprint`].
pub fn compute_fingerprint_from_encoded(encoded: &str) -> SecretChatFingerprint {
    let trimmed = encoded.trim();
    if trimmed.is_empty() {
        return compute_fingerprint(&[]);
    }

    if let Ok(bytes) = decode_key_hash_string(trimmed) {
        return compute_fingerprint(&bytes);
    }

    compute_fingerprint(trimmed.as_bytes())
}

fn decode_key_hash_string(input: &str) -> Result<Vec<u8>, ()> {
    if let Ok(bytes) = hex::decode(input) {
        if !bytes.is_empty() {
            return Ok(bytes);
        }
    }
    for engine in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = engine.decode(input) {
            if !bytes.is_empty() {
                return Ok(bytes);
            }
        }
    }
    Err(())
}

/// Coordinates automatic encryption and secure shredding of TDLib plaintext Secret Chat media
/// through [`MediaVault`], tracking vaulted entries per Secret Chat for guaranteed cleanup.
#[derive(Debug)]
pub struct SecretMediaGuard {
    vault: MediaVault,
    chat_entries: Mutex<BTreeMap<i64, Vec<VaultEntry>>>,
    allowed_ingest_roots: Mutex<Vec<PathBuf>>,
}

impl SecretMediaGuard {
    /// Creates a new guard backed by `vault`, defaulting allowed plaintext ingest roots
    /// fail-closed to the parent directory of `vault` (or `vault` itself if rootless).
    pub fn new(vault: MediaVault) -> Self {
        let default_root = vault
            .root_dir()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| vault.root_dir().to_path_buf());
        Self {
            vault,
            chat_entries: Mutex::new(BTreeMap::new()),
            allowed_ingest_roots: Mutex::new(vec![default_root]),
        }
    }

    /// Replaces the allowed filesystem roots from which plaintext Secret Chat media may be
    /// ingested and shredded (e.g., TDLib's managed `files_directory`).
    pub fn set_allowed_ingest_roots(&self, roots: Vec<PathBuf>) -> CoreResult<()> {
        let mut guard = self.allowed_ingest_roots.lock().map_err(|_| {
            CoreError::InvalidCommand("secret media roots mutex poisoned".into())
        })?;
        *guard = roots;
        Ok(())
    }

    /// Returns a reference to the underlying [`MediaVault`].
    pub fn vault(&self) -> &MediaVault {
        &self.vault
    }

    /// Encrypts `plaintext_path` into [`MediaVault`] under `(chat_id, media_id, mime_type)`
    /// and immediately zero-overwrites and deletes the plaintext source file.
    ///
    /// Rejects any path that does not canonicalize inside an allowed ingest root,
    /// preventing arbitrary file reads or destructive overwrites over WebView IPC.
    pub fn ingest_secret_file(
        &self,
        chat_id: i64,
        media_id: &str,
        mime_type: &str,
        plaintext_path: &Path,
    ) -> CoreResult<VaultEntry> {
        let canonical_target = fs::canonicalize(plaintext_path).map_err(|err| {
            CoreError::InvalidCommand(format!(
                "secret media source path cannot be resolved: {err}"
            ))
        })?;
        let roots = self
            .allowed_ingest_roots
            .lock()
            .map_err(|_| CoreError::InvalidCommand("secret media roots mutex poisoned".into()))?
            .clone();
        let permitted = !roots.is_empty()
            && roots.iter().any(|root| {
                fs::canonicalize(root)
                    .map(|canon_root| canonical_target.starts_with(&canon_root))
                    .unwrap_or(false)
            });
        if !permitted {
            return Err(CoreError::InvalidCommand(
                "secret media source path must reside inside an allowed TDLib files directory"
                    .to_string(),
            ));
        }

        let entry = self
            .vault
            .ingest_and_shred_plaintext(media_id, mime_type, &canonical_target)?;

        let mut guard = self
            .chat_entries
            .lock()
            .map_err(|_| CoreError::InvalidCommand("secret media registry mutex poisoned".into()))?;
        let entries = guard.entry(chat_id).or_default();
        entries.retain(|existing| existing.media_id != entry.media_id);
        entries.push(entry.clone());
        Ok(entry)
    }

    /// Decrypts and authenticates a vaulted Secret Chat media entry into memory.
    pub fn read_secret_media(&self, chat_id: i64, media_id: &str) -> CoreResult<Vec<u8>> {
        let entry = {
            let guard = self.chat_entries.lock().map_err(|_| {
                CoreError::InvalidCommand("secret media registry mutex poisoned".into())
            })?;
            guard
                .get(&chat_id)
                .and_then(|list| list.iter().find(|e| e.media_id == media_id))
                .cloned()
                .ok_or_else(|| {
                    CoreError::NotFound(format!(
                        "secret media '{media_id}' not found for chat {chat_id}"
                    ))
                })?
        };

        let decrypted = self.vault.read_decrypted(&entry)?;
        Ok(decrypted.to_vec())
    }

    /// Returns a snapshot of vaulted media metadata currently tracked for `chat_id`.
    pub fn entries_for_chat(&self, chat_id: i64) -> Vec<VaultEntry> {
        self.chat_entries
            .lock()
            .map(|guard| guard.get(&chat_id).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    /// Securely deletes all vaulted media blobs belonging to `chat_id` (invoked on `close_secret_chat`).
    pub fn wipe_chat_media(&self, chat_id: i64) -> CoreResult<usize> {
        let entries = {
            let mut guard = self.chat_entries.lock().map_err(|_| {
                CoreError::InvalidCommand("secret media registry mutex poisoned".into())
            })?;
            guard.remove(&chat_id).unwrap_or_default()
        };

        let mut wiped = 0usize;
        for entry in entries {
            self.vault.delete_entry(&entry)?;
            wiped += 1;
        }
        Ok(wiped)
    }

    /// Securely purges every vaulted media blob across all Secret Chats (invoked on app lock or close).
    pub fn wipe_all(&self) -> CoreResult<usize> {
        if let Ok(mut guard) = self.chat_entries.lock() {
            guard.clear();
        }
        Ok(self.vault.wipe_all()?)
    }
}
