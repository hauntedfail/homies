//! Encrypted media vault, HMX1 column sealing, and zero-overwrite file deletion.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::SecurityError;
use crate::keys::MasterKey;

/// Magic header prefix for all Homies ChaCha20-Poly1305 envelopes.
pub const HMX1_MAGIC: &[u8; 4] = b"HMX1";

/// Length of the random AEAD nonce in bytes.
pub const HMX1_NONCE_LEN: usize = 12;

/// Length of the Poly1305 authentication tag in bytes.
pub const HMX1_TAG_LEN: usize = 16;

/// Minimum valid size of an `HMX1` ciphertext blob (magic + nonce + tag).
pub const HMX1_MIN_BLOB_LEN: usize = HMX1_MAGIC.len() + HMX1_NONCE_LEN + HMX1_TAG_LEN;

const WIPE_CHUNK_SIZE: usize = 64 * 1024;
const VAULT_FILE_EXT: &str = "hmx1";

/// Seals arbitrary bytes into an `HMX1` envelope (`"HMX1" || 12B nonce || ciphertext+tag`).
pub fn seal_column(
    key: &MasterKey,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, SecurityError> {
    let mut nonce_bytes = [0u8; HMX1_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);

    let cipher = ChaCha20Poly1305::new(key.as_bytes().into());
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|err| SecurityError::Encryption(err.to_string()))?;

    let mut out = Vec::with_capacity(HMX1_MAGIC.len() + HMX1_NONCE_LEN + ciphertext.len());
    out.extend_from_slice(HMX1_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Opens and authenticates an `HMX1` envelope bound to `aad`.
pub fn open_column(key: &MasterKey, aad: &[u8], blob: &[u8]) -> Result<Vec<u8>, SecurityError> {
    if blob.len() < HMX1_MIN_BLOB_LEN {
        return Err(SecurityError::InvalidEnvelope(format!(
            "HMX1 blob truncated: expected at least {HMX1_MIN_BLOB_LEN} bytes, got {}",
            blob.len()
        )));
    }
    if &blob[..HMX1_MAGIC.len()] != HMX1_MAGIC {
        return Err(SecurityError::InvalidEnvelope(
            "invalid HMX1 magic header".to_string(),
        ));
    }

    let nonce_start = HMX1_MAGIC.len();
    let ciphertext_start = nonce_start + HMX1_NONCE_LEN;
    let nonce = Nonce::from_slice(&blob[nonce_start..ciphertext_start]);
    let ciphertext = &blob[ciphertext_start..];

    let cipher = ChaCha20Poly1305::new(key.as_bytes().into());
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| {
            SecurityError::Decryption(
                "HMX1 ciphertext tampered or associated data mismatch".to_string(),
            )
        })
}

/// Overwrites a file's contents with zeros, flushes and syncs to disk, truncates to 0, and removes it.
pub fn secure_delete_file(path: &Path) -> Result<(), SecurityError> {
    let metadata = fs::symlink_metadata(path).map_err(|err| {
        SecurityError::Wipe(format!("cannot inspect '{}': {err}", path.display()))
    })?;

    if metadata.file_type().is_symlink() {
        fs::remove_file(path).map_err(|err| {
            SecurityError::Wipe(format!("cannot unlink symlink '{}': {err}", path.display()))
        })?;
        return Ok(());
    }

    if !metadata.is_file() {
        return Err(SecurityError::Wipe(format!(
            "refusing to wipe non-regular path '{}'",
            path.display()
        )));
    }

    let file_len = metadata.len();
    {
        let mut file = OpenOptions::new().write(true).open(path).map_err(|err| {
            SecurityError::Wipe(format!("cannot open '{}' for wipe: {err}", path.display()))
        })?;

        if file_len > 0 {
            file.seek(SeekFrom::Start(0))?;
            let zero_buf = [0u8; WIPE_CHUNK_SIZE];
            let mut remaining = file_len;
            while remaining > 0 {
                let to_write = usize::try_from(remaining.min(WIPE_CHUNK_SIZE as u64))
                    .unwrap_or(WIPE_CHUNK_SIZE);
                file.write_all(&zero_buf[..to_write])?;
                remaining -= to_write as u64;
            }
            file.flush()?;
            file.sync_all()?;
        }

        file.set_len(0)?;
        file.sync_all()?;
    }

    fs::remove_file(path).map_err(|err| {
        SecurityError::Wipe(format!("cannot remove '{}': {err}", path.display()))
    })?;
    Ok(())
}

/// Metadata descriptor for an encrypted blob stored inside a `MediaVault`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultEntry {
    /// Logical media identifier bound into the AEAD associated data.
    pub media_id: String,
    /// MIME type bound into the AEAD associated data.
    pub mime_type: String,
    /// Filesystem path to the encrypted `.hmx1` blob on disk.
    pub blob_path: PathBuf,
    /// Original plaintext payload length in bytes.
    pub plaintext_len: u64,
}

/// Encrypted local media vault mitigating TDLib's plaintext media and Secret Chat file storage.
pub struct MediaVault {
    root_dir: PathBuf,
    key: MasterKey,
}

impl fmt::Debug for MediaVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaVault")
            .field("root_dir", &self.root_dir)
            .field("key", &"[REDACTED]")
            .finish()
    }
}

impl MediaVault {
    /// Opens or initializes an encrypted media vault rooted at `root_dir`.
    pub fn open(root_dir: impl Into<PathBuf>, key: MasterKey) -> Result<Self, SecurityError> {
        let root_dir = root_dir.into();
        fs::create_dir_all(&root_dir)?;
        Ok(Self { root_dir, key })
    }

    /// Returns the root directory storing encrypted `.hmx1` vault blobs.
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    fn validate_descriptor(media_id: &str, mime_type: &str) -> Result<(), SecurityError> {
        if media_id.trim().is_empty() {
            return Err(SecurityError::InvalidEnvelope(
                "media_id must not be empty".to_string(),
            ));
        }
        if mime_type.trim().is_empty() {
            return Err(SecurityError::InvalidEnvelope(
                "mime_type must not be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn media_aad(media_id: &str, mime_type: &str) -> Vec<u8> {
        format!("homies:media:v1:{media_id}:{mime_type}").into_bytes()
    }

    fn blob_path_for(&self, media_id: &str) -> PathBuf {
        let digest = Sha256::digest(media_id.as_bytes());
        let file_name = format!("{}.{VAULT_FILE_EXT}", hex::encode(digest));
        self.root_dir.join(file_name)
    }

    /// Encrypts in-memory `data` to a vault blob bound to `media_id` and `mime_type`.
    pub fn seal_bytes(
        &self,
        media_id: &str,
        mime_type: &str,
        data: &[u8],
    ) -> Result<VaultEntry, SecurityError> {
        Self::validate_descriptor(media_id, mime_type)?;
        let aad = Self::media_aad(media_id, mime_type);
        let sealed = seal_column(&self.key, &aad, data)?;

        fs::create_dir_all(&self.root_dir)?;
        let blob_path = self.blob_path_for(media_id);

        let mut suffix = [0u8; 8];
        OsRng.fill_bytes(&mut suffix);
        let temp_path = self
            .root_dir
            .join(format!(".tmp-{}.hmx1", hex::encode(suffix)));

        {
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp_path)?;
            file.write_all(&sealed)?;
            file.flush()?;
            file.sync_all()?;
        }

        if let Err(err) = fs::rename(&temp_path, &blob_path) {
            let _ = secure_delete_file(&temp_path);
            return Err(SecurityError::Io(err));
        }

        Ok(VaultEntry {
            media_id: media_id.to_string(),
            mime_type: mime_type.to_string(),
            blob_path,
            plaintext_len: data.len() as u64,
        })
    }

    /// Reads a plaintext file, encrypts it into the vault, and securely wipes the plaintext source.
    pub fn ingest_and_shred_plaintext(
        &self,
        media_id: &str,
        mime_type: &str,
        plaintext_path: &Path,
    ) -> Result<VaultEntry, SecurityError> {
        Self::validate_descriptor(media_id, mime_type)?;
        let plaintext = Zeroizing::new(fs::read(plaintext_path)?);
        let entry = self.seal_bytes(media_id, mime_type, &plaintext)?;
        secure_delete_file(plaintext_path)?;
        Ok(entry)
    }

    fn ensure_within_vault(&self, path: &Path) -> Result<PathBuf, SecurityError> {
        let canonical_root = fs::canonicalize(&self.root_dir)?;
        let canonical_path = fs::canonicalize(path)?;
        if !canonical_path.starts_with(&canonical_root) {
            return Err(SecurityError::InvalidEnvelope(format!(
                "vault entry path '{}' escapes vault root",
                path.display()
            )));
        }
        Ok(canonical_path)
    }

    /// Decrypts and authenticates a vaulted blob back into a zeroizing byte buffer.
    pub fn read_decrypted(&self, entry: &VaultEntry) -> Result<Zeroizing<Vec<u8>>, SecurityError> {
        Self::validate_descriptor(&entry.media_id, &entry.mime_type)?;
        let verified_path = self.ensure_within_vault(&entry.blob_path)?;
        let blob = fs::read(&verified_path)?;
        let aad = Self::media_aad(&entry.media_id, &entry.mime_type);
        let plaintext = open_column(&self.key, &aad, &blob)?;
        Ok(Zeroizing::new(plaintext))
    }

    /// Securely overwrites and deletes a single vaulted blob from disk.
    pub fn delete_entry(&self, entry: &VaultEntry) -> Result<(), SecurityError> {
        if !entry.blob_path.exists() {
            return Ok(());
        }
        let verified_path = self.ensure_within_vault(&entry.blob_path)?;
        secure_delete_file(&verified_path)
    }

    /// Securely overwrites and deletes all encrypted blobs stored in this vault.
    pub fn purge_all(&self) -> Result<usize, SecurityError> {
        if !self.root_dir.exists() {
            return Ok(0);
        }

        let mut purged = 0usize;
        for dir_entry in fs::read_dir(&self.root_dir)? {
            let path = dir_entry?.path();
            if path.is_file() {
                secure_delete_file(&path)?;
                purged += 1;
            }
        }
        Ok(purged)
    }

    /// Alias for `purge_all` to securely wipe every vault entry on lock or exit.
    pub fn wipe_all(&self) -> Result<usize, SecurityError> {
        self.purge_all()
    }
}
