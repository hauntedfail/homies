//! File-backed keystore and platform/build backend selection.
//!
//! # Backend selection (`HOMIES_KEYSTORE`)
//!
//! By default, debug builds on macOS use [`FileKeyStore`] under the application's data directory
//! instead of the macOS Keychain, because ad-hoc signed debug binaries receive a fresh
//! code-signature hash on every rebuild and would otherwise trigger a Keychain ACL prompt on every
//! launch. Release builds on macOS and all builds on Windows and Linux use [`OsKeyStore`].
//!
//! Set `HOMIES_KEYSTORE` to an exact value to override the build default:
//! - `HOMIES_KEYSTORE=os` selects [`KeyStoreBackend::Os`] (native OS credential manager).
//! - `HOMIES_KEYSTORE=file` selects [`KeyStoreBackend::File`] (local file keystore).
//! - Any other value or an unset variable uses the build default.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

use crate::error::SecurityError;
use crate::keys::{validate_account_label, KeyStore, OsKeyStore};

/// Environment variable overriding keystore backend selection (exact `os` or `file`).
pub const KEYSTORE_BACKEND_ENV: &str = "HOMIES_KEYSTORE";

/// Subdirectory created under the app data directory to store the local file keystore.
pub const FILE_KEYSTORE_DIR_NAME: &str = "keystore";

const CORRUPT_ENTRY_ERROR: &str = "file keystore entry contains corrupt JSON";
const SERIALIZE_ENTRY_ERROR: &str = "failed to serialize file keystore entry";

/// Persistent keystore backend choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStoreBackend {
    /// Native OS credential manager (macOS Keychain, Windows Credential Manager, Linux Secret Service).
    Os,
    /// Local `0600` per-account JSON string files under `<data_dir>/keystore`.
    File,
}

impl KeyStoreBackend {
    /// Constructs the [`KeyStore`] implementation for this backend, never touching the OS
    /// credential manager when [`KeyStoreBackend::File`] is selected.
    pub fn open(self, data_dir: &Path) -> Arc<dyn KeyStore> {
        match self {
            Self::Os => Arc::new(OsKeyStore::new()),
            Self::File => Arc::new(FileKeyStore::from_data_dir(data_dir)),
        }
    }
}

fn resolve_backend(
    debug_assertions: bool,
    target_os: &str,
    env_override: Option<&str>,
) -> KeyStoreBackend {
    match env_override {
        Some("os") => KeyStoreBackend::Os,
        Some("file") => KeyStoreBackend::File,
        _ if debug_assertions && target_os == "macos" => KeyStoreBackend::File,
        _ => KeyStoreBackend::Os,
    }
}

/// Resolves the active keystore backend from `HOMIES_KEYSTORE` (exact `os` or `file`),
/// falling back to the build default when unset or set to any other value.
pub fn resolve_keystore_backend() -> KeyStoreBackend {
    let env_override = std::env::var(KEYSTORE_BACKEND_ENV).ok();
    resolve_backend(
        cfg!(debug_assertions),
        std::env::consts::OS,
        env_override.as_deref(),
    )
}

/// Local file-backed keystore storing one `0600` JSON string file per account under a `0700`
/// directory, named by the lowercase hex SHA-256 digest of the validated account label.
#[derive(Clone)]
pub struct FileKeyStore {
    dir_path: PathBuf,
}

impl FileKeyStore {
    /// Creates a file keystore inside `<data_dir>/keystore`.
    pub fn from_data_dir(data_dir: impl AsRef<Path>) -> Self {
        Self {
            dir_path: data_dir.as_ref().join(FILE_KEYSTORE_DIR_NAME),
        }
    }

    /// Returns the keystore directory path.
    pub fn dir_path(&self) -> &Path {
        &self.dir_path
    }

    /// Returns the per-account JSON file path for a validated account label.
    pub fn entry_path(&self, account: &str) -> Result<PathBuf, SecurityError> {
        let account = validate_account_label(account)?;
        let digest = Sha256::digest(account.as_bytes());
        Ok(self.dir_path.join(format!("{}.json", hex::encode(digest))))
    }

    fn ensure_secure_dir(&self) -> Result<(), SecurityError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&self.dir_path)?;
            if !fs::symlink_metadata(&self.dir_path)?.is_dir() {
                return Err(SecurityError::KeyStore(
                    "expected a keystore directory".into(),
                ));
            }
            fs::set_permissions(&self.dir_path, fs::Permissions::from_mode(0o700))?;
        }

        #[cfg(not(unix))]
        {
            fs::create_dir_all(&self.dir_path)?;
        }

        Ok(())
    }
}

impl fmt::Debug for FileKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileKeyStore")
            .field("dir_path", &self.dir_path)
            .finish()
    }
}

impl KeyStore for FileKeyStore {
    fn get_secret(&self, account: &str) -> Result<Option<Zeroizing<String>>, SecurityError> {
        let path = self.entry_path(account)?;
        let raw = match fs::read(path) {
            Ok(bytes) => Zeroizing::new(bytes),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(SecurityError::Io(err)),
        };

        let secret: String = serde_json::from_slice(&raw)
            .map_err(|_| SecurityError::KeyStore(CORRUPT_ENTRY_ERROR.to_string()))?;
        Ok(Some(Zeroizing::new(secret)))
    }

    fn set_secret(&self, account: &str, secret: &str) -> Result<(), SecurityError> {
        let path = self.entry_path(account)?;
        self.ensure_secure_dir()?;

        let mut tmp = NamedTempFile::new_in(&self.dir_path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o600))?;
        }

        serde_json::to_writer(tmp.as_file_mut(), secret).map_err(|err| {
            if err.is_io() {
                SecurityError::Io(err.into())
            } else {
                SecurityError::KeyStore(SERIALIZE_ENTRY_ERROR.to_string())
            }
        })?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)
            .map_err(|err| SecurityError::Io(err.error))?;
        Ok(())
    }

    fn delete_secret(&self, account: &str) -> Result<(), SecurityError> {
        let path = self.entry_path(account)?;
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(SecurityError::Io(err)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{resolve_backend, KeyStoreBackend};

    #[test]
    fn backend_selection_defaults_and_exact_overrides() {
        let cases = [
            // Build defaults when unset
            (true, "macos", None, KeyStoreBackend::File),
            (false, "macos", None, KeyStoreBackend::Os),
            (true, "linux", None, KeyStoreBackend::Os),
            (true, "windows", None, KeyStoreBackend::Os),
            (false, "linux", None, KeyStoreBackend::Os),
            (false, "windows", None, KeyStoreBackend::Os),
            // Exact `os` and `file` overrides
            (true, "macos", Some("os"), KeyStoreBackend::Os),
            (false, "macos", Some("file"), KeyStoreBackend::File),
            (false, "linux", Some("file"), KeyStoreBackend::File),
            // Unknown, empty, or non-exact values fall back to build default
            (true, "macos", Some(""), KeyStoreBackend::File),
            (false, "macos", Some(""), KeyStoreBackend::Os),
            (true, "macos", Some("OS"), KeyStoreBackend::File),
            (false, "macos", Some("FILE"), KeyStoreBackend::Os),
            (true, "macos", Some(" os "), KeyStoreBackend::File),
            (false, "macos", Some(" file "), KeyStoreBackend::Os),
            (true, "macos", Some("unknown"), KeyStoreBackend::File),
            (false, "macos", Some("unknown"), KeyStoreBackend::Os),
        ];

        for (debug, os, env_override, expected) in cases {
            let actual = resolve_backend(debug, os, env_override);
            assert_eq!(actual, expected);
        }
    }
}
