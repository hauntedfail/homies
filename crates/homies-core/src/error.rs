//! Unified error types for the `homies-core` multi-gateway Conduit domain engine.

use homies_hermes::HermesError;
use homies_security::SecurityError;
use thiserror::Error;

/// Convenience result alias for all `homies-core` operations.
pub type CoreResult<T> = Result<T, CoreError>;

/// Unified error type returned by `HomiesEngine`, `LocalIndexStore`, and domain reducers.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Cryptographic, keystore, or vault error from `homies-security`.
    #[error("security error: {0}")]
    Security(#[from] SecurityError),

    /// Hermes Agent gateway or Conduit plugin error from `homies-hermes`.
    #[error("Hermes gateway error: {0}")]
    Hermes(#[from] HermesError),

    /// Local SQLite index database error.
    #[error("SQLite index error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    /// Underlying filesystem or I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Requested entity (gateway, conversation, room, waiting item) was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// Command violated a domain invariant or contained invalid arguments.
    #[error("invalid command: {0}")]
    InvalidCommand(String),

    /// Application is currently locked and requires passcode unlock first.
    #[error("application locked: {0}")]
    Locked(String),
}
