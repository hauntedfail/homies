//! Shell configuration and cross-platform storage path resolution.

use std::fs;
use std::io;
use std::path::PathBuf;

use directories::ProjectDirs;
use homies_security::{KeyStoreBackend, FILE_KEYSTORE_DIR_NAME};
use thiserror::Error;

pub const APP_QUALIFIER: &str = "fail";
pub const APP_ORGANIZATION: &str = "haunted";
pub const APP_NAME: &str = "homies";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not resolve platform application data directory")]
    DataDirUnavailable,
    #[error("shell configuration I/O error: {0}")]
    Io(#[from] io::Error),
}

/// Resolved desktop shell configuration and cross-platform storage layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellConfig {
    pub data_dir: PathBuf,
    pub media_cache_dir: PathBuf,
    pub index_db_path: PathBuf,
}

impl ShellConfig {
    pub fn load_default() -> Result<Self, ConfigError> {
        let proj = ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
            .ok_or(ConfigError::DataDirUnavailable)?;
        Ok(Self::load_for_data_dir(proj.data_local_dir().to_path_buf()))
    }

    pub fn load_for_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        Self {
            media_cache_dir: data_dir.join("media-cache"),
            index_db_path: data_dir.join("index.sqlite3"),
            data_dir,
        }
    }

    pub fn with_base_dir(base_dir: impl Into<PathBuf>) -> Self {
        Self::load_for_data_dir(base_dir)
    }

    /// Returns the encrypted SQLite index path for the selected keystore backend.
    ///
    /// The file backend uses its own index under `<data_dir>/keystore/index.sqlite3` so it never
    /// attempts to decrypt an OS-keyed `<data_dir>/index.sqlite3`.
    pub fn index_db_path_for_backend(&self, backend: KeyStoreBackend) -> PathBuf {
        match backend {
            KeyStoreBackend::Os => self.index_db_path.clone(),
            KeyStoreBackend::File => {
                let dir = self.data_dir.join(FILE_KEYSTORE_DIR_NAME);
                dir.join("index.sqlite3")
            }
        }
    }

    pub fn ensure_directories(&self) -> Result<(), ConfigError> {
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.media_cache_dir)?;
        Ok(())
    }
}
