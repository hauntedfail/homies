//! Desktop runtime lifecycle wrapping `HomiesEngine` over either live `TdJsonTransport`
//! or deterministic `MockTdTransport` offline fallback.

use std::sync::Arc;

use homies_core::{AppStateSnapshot, CoreCommand, CoreError, CoreEvent, CoreResult, HomiesEngine, LocalIndexStore};
use homies_security::{ensure_account_db_key, KeyStore, MasterKey, MediaVault, MemoryKeyStore, OsKeyStore, SecurityError};
use homies_tdlib::{MockTdTransport, TdClient, TdJsonLibrary, TdJsonTransport, TdlibParameters};
use thiserror::Error;
use tokio::sync::broadcast;
use tracing::{info, warn};

use crate::config::{ConfigError, ShellConfig};

const SHELL_INDEX_KEY_ACCOUNT: &str = "homies-shell-index";
const SHELL_TDLIB_KEY_ACCOUNT: &str = "homies-tdlib-default";

/// Errors raised while bootstrapping the desktop engine runtime.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Failed to resolve or initialize shell storage directories.
    #[error("shell configuration error: {0}")]
    Config(#[from] ConfigError),
    /// Failed to provision keystore material or initialize the encrypted media vault.
    #[error("security initialization error: {0}")]
    Security(#[from] SecurityError),
    /// Failed to initialize the domain engine or encrypted SQLite store.
    #[error("core engine initialization error: {0}")]
    Core(#[from] CoreError),
}

/// Unified runtime handle abstracting live `tdjson` execution and offline fallback.
pub enum EngineRuntime {
    /// Production runtime backed by a dynamically loaded `tdjson` shared library.
    Live {
        engine: Arc<HomiesEngine<TdJsonTransport>>,
        tdlib_db_key: MasterKey,
    },
    /// Offline fallback runtime used when `tdjson` is unavailable in dev or test environments.
    Offline {
        engine: Arc<HomiesEngine<MockTdTransport>>,
        reason: String,
    },
}

impl EngineRuntime {
    /// Bootstraps the desktop runtime using the OS keystore when available, falling back
    /// cleanly to an in-memory keystore if the host lacks an active keyring daemon.
    pub fn bootstrap(config: &ShellConfig) -> Result<Self, RuntimeError> {
        config.ensure_directories()?;

        let os_store: Arc<dyn KeyStore> = Arc::new(OsKeyStore::new());
        let (keystore, master_key) = match ensure_account_db_key(os_store.as_ref(), SHELL_INDEX_KEY_ACCOUNT) {
            Ok(key) => (os_store, key),
            Err(err) => {
                warn!(
                    error = %err,
                    "OS keystore unavailable during shell bootstrap; falling back to ephemeral in-memory keystore"
                );
                let mem_store: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
                let key = ensure_account_db_key(mem_store.as_ref(), SHELL_INDEX_KEY_ACCOUNT)?;
                (mem_store, key)
            }
        };

        let store = LocalIndexStore::open_at(&config.index_db_path, master_key.clone())?;
        let vault = MediaVault::open(&config.media_cache_dir, master_key.clone())?;

        if let Some(tdjson_path) = &config.tdjson_path {
            match TdJsonLibrary::load(tdjson_path) {
                Ok(library) => {
                    info!(path = %tdjson_path.display(), "loaded live tdjson shared library");
                    let tdlib_db_key =
                        ensure_account_db_key(keystore.as_ref(), SHELL_TDLIB_KEY_ACCOUNT)?;
                    let transport = TdJsonTransport::new(library);
                    let td_client = TdClient::new(transport);
                    let engine = HomiesEngine::new(td_client, keystore, vault, store, master_key)?;
                    engine
                        .media_guard()
                        .set_allowed_ingest_roots(vec![config.tdlib_files_dir.clone()])?;
                    return Ok(Self::Live {
                        engine: Arc::new(engine),
                        tdlib_db_key,
                    });
                }
                Err(err) => {
                    let reason = format!(
                        "tdjson library at '{}' could not be loaded ({err}); running in offline fallback mode",
                        tdjson_path.display()
                    );
                    warn!("{reason}");
                    let td_client = TdClient::new(MockTdTransport::new());
                    let engine = HomiesEngine::new(td_client, keystore, vault, store, master_key)?;
                    engine
                        .media_guard()
                        .set_allowed_ingest_roots(vec![config.tdlib_files_dir.clone()])?;
                    return Ok(Self::Offline {
                        engine: Arc::new(engine),
                        reason,
                    });
                }
            }
        }

        let reason = format!(
            "tdjson shared library ({}) not found; running in offline fallback mode",
            ShellConfig::platform_tdjson_filename()
        );
        info!("{reason}");
        let td_client = TdClient::new(MockTdTransport::new());
        let engine = HomiesEngine::new(td_client, keystore, vault, store, master_key)?;
        engine
            .media_guard()
            .set_allowed_ingest_roots(vec![config.tdlib_files_dir.clone()])?;
        Ok(Self::Offline {
            engine: Arc::new(engine),
            reason,
        })
    }

    /// Bootstraps an isolated offline runtime backed by [`MemoryKeyStore`] and [`MockTdTransport`].
    pub fn bootstrap_offline(config: &ShellConfig) -> Result<Self, RuntimeError> {
        config.ensure_directories()?;
        let keystore: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
        let master_key = ensure_account_db_key(keystore.as_ref(), SHELL_INDEX_KEY_ACCOUNT)?;
        let store = LocalIndexStore::open_at(&config.index_db_path, master_key.clone())?;
        let vault = MediaVault::open(&config.media_cache_dir, master_key.clone())?;
        let td_client = TdClient::new(MockTdTransport::new());
        let engine = HomiesEngine::new(td_client, keystore, vault, store, master_key)?;
        engine
            .media_guard()
            .set_allowed_ingest_roots(vec![config.tdlib_files_dir.clone()])?;

        Ok(Self::Offline {
            engine: Arc::new(engine),
            reason: "explicit offline runtime bootstrap".to_string(),
        })
    }

    /// Starts background TDLib update pumping on the active Tokio runtime and, in live mode,
    /// applies zero-telemetry privacy options and `setTdlibParameters` before authentication.
    pub async fn start_live_services(&self, config: &ShellConfig) {
        match self {
            Self::Live {
                engine,
                tdlib_db_key,
            } => {
                let pump_active = engine.ensure_td_update_pump();
                info!(pump_active, "ensured live TDLib update pump");
                if let Err(err) = engine.td_client().apply_privacy_startup(None, false).await {
                    warn!(error = %err, "failed to apply TDLib zero-telemetry startup options");
                }
                if let Some(creds) = &config.credentials {
                    let key_b64 = tdlib_db_key.to_base64_zeroizing();
                    let params = TdlibParameters {
                        database_directory: config.tdlib_db_dir.to_string_lossy().into_owned(),
                        files_directory: config.tdlib_files_dir.to_string_lossy().into_owned(),
                        database_encryption_key: key_b64.to_string(),
                        use_file_database: true,
                        use_chat_info_database: true,
                        use_message_database: true,
                        use_secret_chats: true,
                        api_id: creds.api_id(),
                        api_hash: creds.api_hash().to_string(),
                        system_language_code: "en".to_string(),
                        device_model: format!("Homies Desktop ({})", std::env::consts::OS),
                        application_version: env!("CARGO_PKG_VERSION").to_string(),
                    };
                    if let Err(err) = engine.td_client().set_tdlib_parameters(&params).await {
                        warn!(error = %err, "failed to submit setTdlibParameters on startup");
                    } else {
                        info!("submitted encrypted setTdlibParameters to live TDLib");
                    }
                } else {
                    warn!(
                        "TELEGRAM_API_ID / TELEGRAM_API_HASH not configured; live TDLib remains waiting for parameters"
                    );
                }
            }
            Self::Offline { engine, .. } => {
                let _ = engine.ensure_td_update_pump();
            }
        }
    }

    /// Returns `true` when backed by a live `tdjson` shared library.
    pub fn is_live(&self) -> bool {
        matches!(self, Self::Live { .. })
    }

    /// Returns a concise runtime mode identifier (`"live"` or `"offline"`).
    pub fn mode_label(&self) -> &'static str {
        if self.is_live() {
            "live"
        } else {
            "offline"
        }
    }

    /// Returns the human-readable offline fallback explanation when not running live.
    pub fn offline_reason(&self) -> Option<&str> {
        match self {
            Self::Live { .. } => None,
            Self::Offline { reason, .. } => Some(reason.as_str()),
        }
    }

    /// Returns a point-in-time immutable [`AppStateSnapshot`] from the underlying engine.
    pub async fn snapshot(&self) -> AppStateSnapshot {
        match self {
            Self::Live { engine, .. } => engine.snapshot().await,
            Self::Offline { engine, .. } => engine.snapshot().await,
        }
    }

    /// Dispatches a typed [`CoreCommand`] into the underlying [`HomiesEngine`].
    pub async fn dispatch(&self, command: CoreCommand) -> CoreResult<CoreEvent> {
        match self {
            Self::Live { engine, .. } => engine.dispatch(command).await,
            Self::Offline { engine, .. } => engine.dispatch(command).await,
        }
    }

    /// Decrypts a vaulted Secret Chat media blob directly into memory for IPC transfer.
    pub fn read_secret_media(&self, chat_id: i64, media_id: &str) -> CoreResult<Vec<u8>> {
        match self {
            Self::Live { engine, .. } => engine.read_secret_media(chat_id, media_id),
            Self::Offline { engine, .. } => engine.read_secret_media(chat_id, media_id),
        }
    }

    /// Subscribes to the broadcast stream of typed [`CoreEvent`] updates.
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        match self {
            Self::Live { engine, .. } => engine.subscribe(),
            Self::Offline { engine, .. } => engine.subscribe(),
        }
    }

    /// Securely purges all vaulted Secret Chat media blobs and locks the application on exit.
    pub async fn lock_and_purge_on_exit(&self) -> CoreResult<usize> {
        let purged = match self {
            Self::Live { engine, .. } => engine.media_guard().vault().purge_all()?,
            Self::Offline { engine, .. } => engine.media_guard().vault().purge_all()?,
        };

        match self.dispatch(CoreCommand::LockApp).await {
            Ok(_) | Err(CoreError::Locked(_)) => Ok(purged),
            Err(err) => Err(err),
        }
    }
}
