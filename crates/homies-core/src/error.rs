//! Unified error types for the `homies-core` domain engine.

use homies_hermes::HermesError;
use homies_security::SecurityError;
use homies_tdlib::TdError;
use thiserror::Error;

/// Convenience result alias for all `homies-core` operations.
pub type CoreResult<T> = Result<T, CoreError>;

/// Unified error type returned by `HomiesEngine`, `LocalIndexStore`, and domain reducers.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Cryptographic, keystore, vault, or privacy policy error from `homies-security`.
    #[error("security error: {0}")]
    Security(#[from] SecurityError),

    /// Telegram protocol or transport error from `homies-tdlib` (Plane A).
    #[error("TDLib error: {0}")]
    Tdlib(#[from] TdError),

    /// Hermes Agent gateway protocol or WebSocket error from `homies-hermes` (Plane B).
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

    /// Requested entity (account, chat, topic, agent, or media blob) was not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// Command violated a domain invariant or contained invalid arguments.
    #[error("invalid command: {0}")]
    InvalidCommand(String),

    /// Application is currently locked and requires passcode unlock first.
    #[error("application locked: {0}")]
    Locked(String),

    /// Isolated failure on either Plane A (Telegram) or Plane B (Hermes).
    #[error("{plane} plane error: {message}")]
    PlaneError {
        /// Identifier of the failing plane (`telegram` or `hermes`).
        plane: String,
        /// Human-readable error detail.
        message: String,
    },
}

impl CoreError {
    /// Creates an isolated plane error without impacting the peer plane.
    pub fn plane(plane: impl Into<String>, message: impl Into<String>) -> Self {
        Self::PlaneError {
            plane: plane.into(),
            message: message.into(),
        }
    }
}
