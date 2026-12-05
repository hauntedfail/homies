//! Shell configuration, redacted Telegram API credentials, and platform path resolution.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use thiserror::Error;

/// Organization qualifier passed to [`ProjectDirs::from`].
pub const APP_QUALIFIER: &str = "fail";
/// Organization name passed to [`ProjectDirs::from`].
pub const APP_ORGANIZATION: &str = "haunted";
/// Application name passed to [`ProjectDirs::from`].
pub const APP_NAME: &str = "homies";

/// Environment variable overriding the Telegram API identifier.
pub const ENV_TELEGRAM_API_ID: &str = "TELEGRAM_API_ID";
/// Environment variable overriding the Telegram API hash.
pub const ENV_TELEGRAM_API_HASH: &str = "TELEGRAM_API_HASH";
/// Environment variable pointing directly to a `tdjson` shared library binary.
pub const ENV_TDJSON_PATH: &str = "HOMIES_TDJSON_PATH";

/// Errors produced while resolving desktop shell paths or configuration.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Platform directories could not be resolved by the OS.
    #[error("could not resolve platform application data directory")]
    DataDirUnavailable,
    /// Telegram API credentials failed validation.
    #[error("invalid Telegram credentials: {0}")]
    InvalidCredentials(String),
    /// Filesystem I/O failure while creating data directories.
    #[error("shell configuration I/O error: {0}")]
    Io(#[from] io::Error),
}

/// Telegram API credentials with redacted `Debug` output so `api_hash` never leaks into logs.
#[derive(Clone, PartialEq, Eq)]
pub struct TelegramCredentials {
    /// Positive Telegram application identifier (`api_id`).
    pub api_id: i32,
    /// Telegram application hash (`api_hash`), redacted in debug formatting.
    pub api_hash: String,
}

impl TelegramCredentials {
    /// Validates and constructs a [`TelegramCredentials`] pair.
    pub fn new(api_id: i32, api_hash: impl Into<String>) -> Result<Self, ConfigError> {
        if api_id <= 0 {
            return Err(ConfigError::InvalidCredentials(
                "api_id must be a positive integer".to_string(),
            ));
        }
        let api_hash = api_hash.into().trim().to_string();
        if api_hash.is_empty() {
            return Err(ConfigError::InvalidCredentials(
                "api_hash must not be empty".to_string(),
            ));
        }
        Ok(Self { api_id, api_hash })
    }

    /// Parses optional raw `api_id` and `api_hash` strings into validated credentials.
    pub fn parse(raw_id: Option<&str>, raw_hash: Option<&str>) -> Option<Self> {
        let id = raw_id?.trim().parse::<i32>().ok()?;
        let hash = raw_hash?.trim();
        Self::new(id, hash).ok()
    }

    /// Loads Telegram credentials from runtime environment variables, falling back to
    /// compile-time `option_env!` values when runtime variables are unset.
    pub fn from_env_or_compile_time() -> Option<Self> {
        let runtime_id = std::env::var(ENV_TELEGRAM_API_ID).ok();
        let runtime_hash = std::env::var(ENV_TELEGRAM_API_HASH).ok();

        let effective_id = runtime_id
            .as_deref()
            .or(option_env!("TELEGRAM_API_ID"));
        let effective_hash = runtime_hash
            .as_deref()
            .or(option_env!("TELEGRAM_API_HASH"));

        Self::parse(effective_id, effective_hash)
    }

    /// Returns the numeric Telegram `api_id`.
    pub fn api_id(&self) -> i32 {
        self.api_id
    }

    /// Borrows the Telegram `api_hash`.
    pub fn api_hash(&self) -> &str {
        &self.api_hash
    }
}

impl fmt::Debug for TelegramCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TelegramCredentials")
            .field("api_id", &self.api_id)
            .field("api_hash", &"[REDACTED]")
            .finish()
    }
}

/// Resolved desktop shell configuration and cross-platform storage layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellConfig {
    /// Optional Telegram API credentials loaded from runtime env or compile-time env.
    pub credentials: Option<TelegramCredentials>,
    /// Root application data directory for Homies.
    pub data_dir: PathBuf,
    /// Directory storing encrypted media vault blobs (`$APPLOCALDATA/media-cache`).
    pub media_cache_dir: PathBuf,
    /// Encrypted SQLite local index file path.
    pub index_db_path: PathBuf,
    /// Isolated directory for TDLib database files.
    pub tdlib_db_dir: PathBuf,
    /// Managed directory for TDLib temporary downloaded media files.
    pub tdlib_files_dir: PathBuf,
    /// Resolved path to the `tdjson` shared library, if discovered on disk.
    pub tdjson_path: Option<PathBuf>,
}

impl ShellConfig {
    /// Resolves shell paths from [`ProjectDirs`] and discovers `tdjson` and Telegram credentials.
    pub fn load_default() -> Result<Self, ConfigError> {
        let proj = ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
            .ok_or(ConfigError::DataDirUnavailable)?;
        Ok(Self::load_for_data_dir(proj.data_local_dir().to_path_buf()))
    }

    /// Resolves shell configuration rooted at an explicit `data_dir` (e.g., Tauri's
    /// `app_local_data_dir()`) while loading credentials and `tdjson` discovery normally.
    pub fn load_for_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let env_tdjson = std::env::var_os(ENV_TDJSON_PATH).map(PathBuf::from);
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));

        let tdjson_path = Self::resolve_tdjson_path(env_tdjson.as_deref(), exe_dir.as_deref());
        Self {
            credentials: TelegramCredentials::from_env_or_compile_time(),
            media_cache_dir: data_dir.join("media-cache"),
            index_db_path: data_dir.join("index.sqlite3"),
            tdlib_db_dir: data_dir.join("tdlib"),
            tdlib_files_dir: data_dir.join("tdlib-files"),
            data_dir,
            tdjson_path,
        }
    }

    /// Constructs an isolated [`ShellConfig`] rooted at `base_dir` for offline tests.
    pub fn with_base_dir(base_dir: impl Into<PathBuf>) -> Self {
        let data_dir = base_dir.into();
        Self {
            credentials: None,
            media_cache_dir: data_dir.join("media-cache"),
            index_db_path: data_dir.join("index.sqlite3"),
            tdlib_db_dir: data_dir.join("tdlib"),
            tdlib_files_dir: data_dir.join("tdlib-files"),
            data_dir,
            tdjson_path: None,
        }
    }

    /// Creates all required local data directories if they do not exist yet.
    pub fn ensure_directories(&self) -> Result<(), ConfigError> {
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.media_cache_dir)?;
        fs::create_dir_all(&self.tdlib_db_dir)?;
        fs::create_dir_all(&self.tdlib_files_dir)?;
        Ok(())
    }

    /// Returns the expected dynamic library filename for TDLib on the active OS.
    pub const fn platform_tdjson_filename() -> &'static str {
        #[cfg(target_os = "windows")]
        {
            "tdjson.dll"
        }
        #[cfg(target_os = "macos")]
        {
            "libtdjson.dylib"
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            "libtdjson.so"
        }
    }

    /// Computes ordered candidate paths for locating the bundled or overridden `tdjson` library.
    pub fn tdjson_candidate_paths(
        env_override: Option<&Path>,
        exe_dir: Option<&Path>,
    ) -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        if let Some(override_path) = env_override {
            if !override_path.as_os_str().is_empty() {
                candidates.push(override_path.to_path_buf());
            }
        }

        let lib_name = Self::platform_tdjson_filename();
        if let Some(dir) = exe_dir {
            candidates.push(dir.join(lib_name));
            candidates.push(dir.join("libs").join(lib_name));
            #[cfg(target_os = "macos")]
            {
                candidates.push(dir.join("../Frameworks").join(lib_name));
            }
        }

        candidates
    }

    /// Returns the first existing `tdjson` shared library candidate on disk, if any.
    pub fn resolve_tdjson_path(
        env_override: Option<&Path>,
        exe_dir: Option<&Path>,
    ) -> Option<PathBuf> {
        Self::tdjson_candidate_paths(env_override, exe_dir)
            .into_iter()
            .find(|candidate| candidate.is_file())
    }
}
