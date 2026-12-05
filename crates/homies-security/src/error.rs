//! Error types for `homies-security`.

use thiserror::Error;

/// Unified error type for keystore, KDF, encryption, wipe, and network policy operations.
#[derive(Debug, Error)]
pub enum SecurityError {
    /// Operating-system or in-memory keystore failure.
    #[error("keystore error: {0}")]
    KeyStore(String),

    /// Requested secret does not exist in the keystore.
    #[error("secret not found for account '{0}'")]
    SecretNotFound(String),

    /// Key material has an invalid encoding or unexpected byte length.
    #[error("invalid key material: {0}")]
    InvalidKeyMaterial(String),

    /// User passcode does not satisfy minimum length or strength requirements.
    #[error("passcode too weak: minimum {min_len} non-whitespace characters required")]
    WeakPasscode {
        /// Minimum accepted character count.
        min_len: usize,
    },

    /// Argon2id key derivation failure or invalid parameters.
    #[error("key derivation failed: {0}")]
    Kdf(String),

    /// Authenticated encryption failed.
    #[error("encryption failed: {0}")]
    Encryption(String),

    /// Authenticated decryption or AAD verification failed.
    #[error("decryption or authentication failed: {0}")]
    Decryption(String),

    /// Encrypted blob header, magic bytes, or payload length is malformed.
    #[error("invalid ciphertext envelope: {0}")]
    InvalidEnvelope(String),

    /// Secure overwrite or file removal failed.
    #[error("secure wipe failed: {0}")]
    Wipe(String),

    /// Proxy configuration failed validation.
    #[error("invalid proxy configuration: {0}")]
    InvalidProxy(String),

    /// Zero-telemetry or privacy policy invariant was violated.
    #[error("privacy policy violation: {0}")]
    PrivacyViolation(String),

    /// Underlying filesystem or I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Convenience result alias for security operations.
pub type SecurityResult<T> = Result<T, SecurityError>;
