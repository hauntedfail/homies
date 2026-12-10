//! Desktop runtime lifecycle wrapping the multi-gateway Conduit `HomiesEngine`.

use std::sync::Arc;

use homies_core::{
    AppStateSnapshot, CoreCommand, CoreError, CoreEvent, CoreResult, HomiesEngine,
    IdentityFileKind, IdentityFileReadResult, IdentityFileWriteResult, LocalIndexStore,
};
use homies_security::{ensure_account_db_key, KeyStore, MemoryKeyStore, OsKeyStore, SecurityError};
use thiserror::Error;
use tokio::sync::broadcast;
use tracing::warn;

use crate::config::{ConfigError, ShellConfig};

const SHELL_INDEX_KEY_ACCOUNT: &str = "homies-shell-index";

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("shell configuration error: {0}")]
    Config(#[from] ConfigError),
    #[error("security initialization error: {0}")]
    Security(#[from] SecurityError),
    #[error("core engine initialization error: {0}")]
    Core(#[from] CoreError),
}

/// Desktop runtime owning the initialized `HomiesEngine`.
pub struct EngineRuntime {
    engine: Arc<HomiesEngine>,
    mode_label: &'static str,
}

impl EngineRuntime {
    /// Bootstraps the desktop runtime using the OS keystore when available, falling back
    /// cleanly to an in-memory keystore if the host lacks an active keyring daemon.
    pub fn bootstrap(config: &ShellConfig) -> Result<Self, RuntimeError> {
        config.ensure_directories()?;

        let os_store: Arc<dyn KeyStore> = Arc::new(OsKeyStore::new());
        let (keystore, master_key) = match ensure_account_db_key(
            os_store.as_ref(),
            SHELL_INDEX_KEY_ACCOUNT,
        ) {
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
        let engine = Arc::new(HomiesEngine::new(keystore, store, master_key)?);

        Ok(Self {
            engine,
            mode_label: "conduit",
        })
    }

    /// Bootstraps an isolated offline runtime backed by [`MemoryKeyStore`].
    pub fn bootstrap_offline(config: &ShellConfig) -> Result<Self, RuntimeError> {
        config.ensure_directories()?;
        let keystore: Arc<dyn KeyStore> = Arc::new(MemoryKeyStore::new());
        let master_key = ensure_account_db_key(keystore.as_ref(), SHELL_INDEX_KEY_ACCOUNT)?;
        let store = LocalIndexStore::open_at(&config.index_db_path, master_key.clone())?;
        let engine = Arc::new(HomiesEngine::new(keystore, store, master_key)?);

        Ok(Self {
            engine,
            mode_label: "offline",
        })
    }

    /// Starts the background sync loop, auto-imports local gateways on first run, and connects enabled gateways.
    pub async fn start_live_services(&self, _config: &ShellConfig) {
        self.engine.start_background_sync();
        let eng = Arc::clone(&self.engine);
        tokio::spawn(async move {
            if eng.gateway_count() == 0 {
                let _ = eng.auto_import_local_sources().await;
            }
            eng.auto_connect_gateways().await;
        });
    }

    pub fn mode_label(&self) -> &'static str {
        self.mode_label
    }

    pub async fn snapshot(&self) -> AppStateSnapshot {
        self.engine.snapshot().await
    }

    pub async fn dispatch(&self, command: CoreCommand) -> CoreResult<CoreEvent> {
        self.engine.dispatch(command).await
    }

    pub async fn read_identity_file(
        &self,
        gateway_id: &str,
        profile: &str,
        file: IdentityFileKind,
    ) -> CoreResult<IdentityFileReadResult> {
        self.engine
            .read_identity_file(gateway_id, profile, file)
            .await
    }

    pub async fn write_identity_file(
        &self,
        gateway_id: &str,
        profile: &str,
        file: IdentityFileKind,
        content: &str,
    ) -> CoreResult<IdentityFileWriteResult> {
        self.engine
            .write_identity_file(gateway_id, profile, file, content)
            .await
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.engine.subscribe()
    }

    pub async fn lock_on_exit(&self) -> CoreResult<()> {
        match self.dispatch(CoreCommand::LockApp).await {
            Ok(_) | Err(CoreError::Locked(_)) => Ok(()),
            Err(err) => Err(err),
        }
    }
}
