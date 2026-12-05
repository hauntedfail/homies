//! Argon2id passcode key derivation and authenticated master-key wrapping.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::SecurityError;
use crate::keys::{MasterKey, MASTER_KEY_LEN};

/// Minimum accepted passcode length in Unicode scalar values.
pub const MIN_PASSCODE_LEN: usize = 8;

/// Associated authenticated data bound to key-wrap envelopes.
pub const KEYWRAP_AAD: &[u8] = b"homies:keywrap:v1";

/// Length of the random Argon2id salt in bytes.
pub const SALT_LEN: usize = 16;

/// Length of the ChaCha20-Poly1305 nonce in bytes.
pub const WRAP_NONCE_LEN: usize = 12;

/// Current serialization format version for `DerivedWrap`.
pub const DERIVED_WRAP_VERSION: u8 = 1;

/// Upper bound for memory cost accepted when unwrapping untrusted envelopes (1 GiB).
const MAX_MEMORY_KIB: u32 = 1_048_576;

/// Upper bound for iteration count accepted when unwrapping untrusted envelopes.
const MAX_ITERATIONS: u32 = 64;

/// Upper bound for parallelism lanes accepted when unwrapping untrusted envelopes.
const MAX_PARALLELISM: u32 = 16;

/// Serializable Argon2id cost parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Argon2Params {
    /// Memory cost in KiB (OWASP baseline default: 19,456 KiB = 19 MiB).
    pub memory_kib: u32,
    /// Time cost (iteration count).
    pub iterations: u32,
    /// Degree of parallelism (lanes).
    pub parallelism: u32,
}

impl Default for Argon2Params {
    fn default() -> Self {
        // OWASP recommended Argon2id interactive baseline (19 MiB, 2 iterations, 1 lane).
        Self {
            memory_kib: 19_456,
            iterations: 2,
            parallelism: 1,
        }
    }
}

impl Argon2Params {
    /// Validates and converts parameters into `argon2::Params`.
    pub fn to_argon2_params(self) -> Result<Params, SecurityError> {
        if self.memory_kib < 8 || self.memory_kib > MAX_MEMORY_KIB {
            return Err(SecurityError::Kdf(format!(
                "argon2 memory_kib {} out of allowed bounds [8, {MAX_MEMORY_KIB}]",
                self.memory_kib
            )));
        }
        if self.iterations == 0 || self.iterations > MAX_ITERATIONS {
            return Err(SecurityError::Kdf(format!(
                "argon2 iterations {} out of allowed bounds [1, {MAX_ITERATIONS}]",
                self.iterations
            )));
        }
        if self.parallelism == 0 || self.parallelism > MAX_PARALLELISM {
            return Err(SecurityError::Kdf(format!(
                "argon2 parallelism {} out of allowed bounds [1, {MAX_PARALLELISM}]",
                self.parallelism
            )));
        }
        Params::new(
            self.memory_kib,
            self.iterations,
            self.parallelism,
            Some(MASTER_KEY_LEN),
        )
        .map_err(|err| SecurityError::Kdf(err.to_string()))
    }
}

/// Serializable envelope holding a passcode-wrapped `MasterKey`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivedWrap {
    /// Envelope schema version (currently `1`).
    pub version: u8,
    /// Base64-encoded random Argon2id salt.
    pub salt_b64: String,
    /// Argon2id parameters used to derive the key-encryption key.
    pub params: Argon2Params,
    /// Base64-encoded 12-byte ChaCha20-Poly1305 nonce.
    pub nonce_b64: String,
    /// Base64-encoded ChaCha20-Poly1305 ciphertext and Poly1305 authentication tag.
    pub ciphertext_b64: String,
}

/// Argon2id passcode key derivation helper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PasscodeKdf {
    params: Argon2Params,
}

impl PasscodeKdf {
    /// Creates a KDF instance with explicit Argon2id parameters.
    pub fn new(params: Argon2Params) -> Result<Self, SecurityError> {
        let _ = params.to_argon2_params()?;
        Ok(Self { params })
    }

    /// Returns the configured Argon2id parameters.
    pub fn params(&self) -> Argon2Params {
        self.params
    }

    /// Validates passcode length and rejects empty or whitespace-only inputs.
    pub fn validate_passcode(passcode: &str) -> Result<(), SecurityError> {
        if passcode.trim().is_empty() || passcode.chars().count() < MIN_PASSCODE_LEN {
            return Err(SecurityError::WeakPasscode {
                min_len: MIN_PASSCODE_LEN,
            });
        }
        Ok(())
    }

    /// Derives a deterministic 32-byte key from `passcode` and `salt` via Argon2id.
    pub fn derive_key(&self, passcode: &str, salt: &[u8]) -> Result<MasterKey, SecurityError> {
        Self::validate_passcode(passcode)?;
        if salt.len() < SALT_LEN {
            return Err(SecurityError::Kdf(format!(
                "salt must be at least {SALT_LEN} bytes, got {}",
                salt.len()
            )));
        }

        let argon2_params = self.params.to_argon2_params()?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon2_params);
        let mut output = Zeroizing::new([0u8; MASTER_KEY_LEN]);
        argon2
            .hash_password_into(passcode.as_bytes(), salt, output.as_mut())
            .map_err(|err| SecurityError::Kdf(err.to_string()))?;

        Ok(MasterKey::from_bytes(*output))
    }

    /// Wraps `master` with a key derived from `passcode` using a fresh random salt and nonce.
    pub fn wrap_master_key(
        &self,
        master: &MasterKey,
        passcode: &str,
    ) -> Result<DerivedWrap, SecurityError> {
        Self::validate_passcode(passcode)?;

        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);

        let mut nonce_bytes = [0u8; WRAP_NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);

        let kek = self.derive_key(passcode, &salt)?;
        let cipher = ChaCha20Poly1305::new(kek.as_bytes().into());
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: master.as_bytes(),
                    aad: KEYWRAP_AAD,
                },
            )
            .map_err(|err| SecurityError::Encryption(err.to_string()))?;

        Ok(DerivedWrap {
            version: DERIVED_WRAP_VERSION,
            salt_b64: BASE64_STANDARD.encode(salt),
            params: self.params,
            nonce_b64: BASE64_STANDARD.encode(nonce_bytes),
            ciphertext_b64: BASE64_STANDARD.encode(ciphertext),
        })
    }

    /// Unwraps a `DerivedWrap` envelope using `passcode` and authenticates `KEYWRAP_AAD`.
    pub fn unwrap_master_key(
        wrapped: &DerivedWrap,
        passcode: &str,
    ) -> Result<MasterKey, SecurityError> {
        Self::validate_passcode(passcode)?;

        if wrapped.version != DERIVED_WRAP_VERSION {
            return Err(SecurityError::InvalidEnvelope(format!(
                "unsupported key-wrap version {}",
                wrapped.version
            )));
        }

        let salt = BASE64_STANDARD
            .decode(wrapped.salt_b64.trim())
            .map_err(|err| SecurityError::InvalidEnvelope(format!("invalid salt base64: {err}")))?;
        let nonce_bytes = BASE64_STANDARD
            .decode(wrapped.nonce_b64.trim())
            .map_err(|err| {
                SecurityError::InvalidEnvelope(format!("invalid nonce base64: {err}"))
            })?;
        if nonce_bytes.len() != WRAP_NONCE_LEN {
            return Err(SecurityError::InvalidEnvelope(format!(
                "expected {WRAP_NONCE_LEN}-byte nonce, got {}",
                nonce_bytes.len()
            )));
        }
        let ciphertext = BASE64_STANDARD
            .decode(wrapped.ciphertext_b64.trim())
            .map_err(|err| {
                SecurityError::InvalidEnvelope(format!("invalid ciphertext base64: {err}"))
            })?;

        let kdf = Self::new(wrapped.params)?;
        let kek = kdf.derive_key(passcode, &salt)?;
        let cipher = ChaCha20Poly1305::new(kek.as_bytes().into());
        let nonce = Nonce::from_slice(&nonce_bytes);
        let plaintext = Zeroizing::new(
            cipher
                .decrypt(
                    nonce,
                    Payload {
                        msg: &ciphertext,
                        aad: KEYWRAP_AAD,
                    },
                )
                .map_err(|_| {
                    SecurityError::Decryption(
                        "passcode incorrect or wrapped key authentication failed".to_string(),
                    )
                })?,
        );

        MasterKey::try_from_slice(&plaintext)
    }
}

/// Wraps a `MasterKey` with default Argon2id parameters and ChaCha20-Poly1305.
pub fn wrap_master_key(master: &MasterKey, passcode: &str) -> Result<DerivedWrap, SecurityError> {
    PasscodeKdf::default().wrap_master_key(master, passcode)
}

/// Unwraps a `DerivedWrap` envelope using `passcode`.
pub fn unwrap_master_key(
    wrapped: &DerivedWrap,
    passcode: &str,
) -> Result<MasterKey, SecurityError> {
    PasscodeKdf::unwrap_master_key(wrapped, passcode)
}
