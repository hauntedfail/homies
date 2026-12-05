//! Pre-auth proxy validation, privacy-first network policy, and zero-telemetry audit helpers.

use std::collections::BTreeMap;
use std::fmt;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::SecurityError;

/// Maximum accepted decoded length in bytes for an MTProto Fake-TLS secret.
const MAX_MTPROTO_SECRET_BYTES: usize = 512;

/// Required TDLib startup privacy options that must all be enabled (`true`).
pub const REQUIRED_PRIVACY_OPTIONS: &[&str] = &[
    "disable_network_statistics",
    "disable_persistent_network_statistics",
    "disable_top_chats",
    "ignore_inline_thumbnails",
    "ignore_file_names",
    "use_pfs",
    "use_storage_optimizer",
];

/// Supported Telegram pre-auth proxy protocol kinds.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProxyKind {
    /// SOCKS5 proxy with optional username/password authentication.
    Socks5 {
        /// Optional SOCKS5 username.
        username: Option<String>,
        /// Optional SOCKS5 password.
        password: Option<String>,
    },
    /// HTTP CONNECT or HTTP-only proxy with optional authentication.
    Http {
        /// Optional HTTP proxy username.
        username: Option<String>,
        /// Optional HTTP proxy password.
        password: Option<String>,
        /// When `true`, restrict proxy to HTTP-only requests rather than CONNECT tunneling.
        http_only: bool,
    },
    /// Telegram MTProto proxy using a hex or base64-encoded secret.
    MtProto {
        /// MTProto proxy secret (16B plain, 17B `dd`-prefixed, or 18B+ `ee` Fake-TLS).
        secret: String,
    },
}

impl fmt::Debug for ProxyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks5 { username, password } => f
                .debug_struct("Socks5")
                .field("username", username)
                .field("password", &password.as_ref().map(|_| "[REDACTED]"))
                .finish(),
            Self::Http {
                username,
                password,
                http_only,
            } => f
                .debug_struct("Http")
                .field("username", username)
                .field("password", &password.as_ref().map(|_| "[REDACTED]"))
                .field("http_only", http_only)
                .finish(),
            Self::MtProto { .. } => f
                .debug_struct("MtProto")
                .field("secret", &"[REDACTED]")
                .finish(),
        }
    }
}

/// Pre-auth Telegram proxy configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyConfig {
    /// Hostname or IP address (no scheme, path, or whitespace).
    pub server: String,
    /// TCP port in range `1..=65535`.
    pub port: u16,
    /// Proxy protocol and credentials.
    pub kind: ProxyKind,
    /// Whether this proxy should be actively used before authentication.
    pub enabled: bool,
}

impl ProxyConfig {
    /// Validates host, port, credentials, and MTProto secret syntax strictly.
    pub fn validate(&self) -> Result<(), SecurityError> {
        validate_server(&self.server)?;
        if self.port == 0 {
            return Err(SecurityError::InvalidProxy(
                "proxy port must be in range 1..=65535".to_string(),
            ));
        }

        match &self.kind {
            ProxyKind::Socks5 { username, password }
            | ProxyKind::Http {
                username, password, ..
            } => validate_optional_credentials(username.as_deref(), password.as_deref()),
            ProxyKind::MtProto { secret } => validate_mtproto_secret(secret),
        }
    }
}

fn validate_server(server: &str) -> Result<(), SecurityError> {
    if server.is_empty() {
        return Err(SecurityError::InvalidProxy(
            "proxy server host must not be empty".to_string(),
        ));
    }
    if server
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(SecurityError::InvalidProxy(
            "proxy server host must not contain whitespace or control characters".to_string(),
        ));
    }
    if server.contains("://") || server.contains('/') || server.contains('\\') {
        return Err(SecurityError::InvalidProxy(
            "proxy server must be a bare hostname or IP without scheme or path".to_string(),
        ));
    }
    Ok(())
}

fn validate_optional_credentials(
    username: Option<&str>,
    password: Option<&str>,
) -> Result<(), SecurityError> {
    if let Some(user) = username {
        if user.is_empty() || user.chars().any(char::is_control) {
            return Err(SecurityError::InvalidProxy(
                "proxy username must be non-empty and free of control characters".to_string(),
            ));
        }
    }
    if let Some(pass) = password {
        if username.is_none() {
            return Err(SecurityError::InvalidProxy(
                "proxy password requires a username".to_string(),
            ));
        }
        if pass.is_empty() || pass.chars().any(char::is_control) {
            return Err(SecurityError::InvalidProxy(
                "proxy password must be non-empty and free of control characters".to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_mtproto_secret(secret: &str) -> Result<(), SecurityError> {
    if secret.is_empty() {
        return Err(SecurityError::InvalidProxy(
            "MTProto secret must not be empty".to_string(),
        ));
    }
    if secret
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(SecurityError::InvalidProxy(
            "MTProto secret must not contain whitespace or control characters".to_string(),
        ));
    }

    // Prefer hex decoding when every character is an ASCII hex digit and length is even.
    let decoded = if secret.len().is_multiple_of(2) && secret.bytes().all(|b| b.is_ascii_hexdigit())
    {
        hex::decode(secret)
            .map_err(|err| SecurityError::InvalidProxy(format!("invalid hex MTProto secret: {err}")))?
    } else {
        decode_mtproto_base64(secret)?
    };

    validate_mtproto_secret_bytes(&decoded)
}

fn decode_mtproto_base64(secret: &str) -> Result<Vec<u8>, SecurityError> {
    URL_SAFE_NO_PAD
        .decode(secret)
        .or_else(|_| URL_SAFE.decode(secret))
        .or_else(|_| STANDARD_NO_PAD.decode(secret))
        .or_else(|_| STANDARD.decode(secret))
        .map_err(|_| {
            SecurityError::InvalidProxy(
                "MTProto secret must be valid hexadecimal or base64".to_string(),
            )
        })
}

fn validate_mtproto_secret_bytes(bytes: &[u8]) -> Result<(), SecurityError> {
    if bytes.len() == 16 {
        return Ok(());
    }
    if bytes.len() == 17 && bytes[0] == 0xdd {
        return Ok(());
    }
    if bytes.len() >= 18 && bytes.len() <= MAX_MTPROTO_SECRET_BYTES && bytes[0] == 0xee {
        let domain = &bytes[17..];
        let domain_valid = std::str::from_utf8(domain).is_ok_and(|host| {
            !host.is_empty() && !host.chars().any(|c| c.is_whitespace() || c.is_control())
        });
        if domain_valid {
            return Ok(());
        }
        return Err(SecurityError::InvalidProxy(
            "MTProto ee secret contains an invalid Fake-TLS domain suffix".to_string(),
        ));
    }

    Err(SecurityError::InvalidProxy(format!(
        "MTProto secret decoded to {} bytes with invalid length or prefix",
        bytes.len()
    )))
}

/// Privacy-first network and media download policy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkPolicy {
    /// When `true`, all outbound network traffic is blocked (`networkTypeNone`).
    pub kill_switch_enabled: bool,
    /// Whether standard chat media auto-downloads (defaults to `false`).
    pub auto_download_media: bool,
    /// Whether Secret Chat media auto-downloads (must remain `false` for vault safety).
    pub auto_download_secret_media: bool,
    /// Optional pre-auth proxy configuration.
    pub proxy: Option<ProxyConfig>,
}

impl NetworkPolicy {
    /// Validates the entire network policy, including any configured proxy.
    pub fn validate(&self) -> Result<(), SecurityError> {
        if let Some(proxy) = &self.proxy {
            proxy.validate()?;
        }
        Ok(())
    }

    /// Returns `true` when outbound traffic is permitted (kill-switch is off).
    pub fn allows_network(&self) -> bool {
        !self.kill_switch_enabled
    }

    /// Returns the active proxy if one is configured, enabled, and not blocked by the kill-switch.
    pub fn active_proxy(&self) -> Option<&ProxyConfig> {
        if self.kill_switch_enabled {
            return None;
        }
        self.proxy.as_ref().filter(|proxy| proxy.enabled)
    }

    /// Updates the network kill-switch state.
    pub fn set_kill_switch(&mut self, enabled: bool) {
        self.kill_switch_enabled = enabled;
    }

    /// Validates and sets or clears the configured pre-auth proxy.
    pub fn set_proxy(&mut self, proxy: Option<ProxyConfig>) -> Result<(), SecurityError> {
        if let Some(cfg) = &proxy {
            cfg.validate()?;
        }
        self.proxy = proxy;
        Ok(())
    }
}

/// Summary produced when zero-telemetry startup invariants pass inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyAuditReport {
    /// Confirms all required zero-telemetry TDLib options are enabled.
    pub zero_telemetry_verified: bool,
    /// Confirms Secret Chat media auto-download is disabled.
    pub secret_media_protected: bool,
    /// Reflects whether the network kill-switch is currently engaged.
    pub kill_switch_active: bool,
    /// Reflects whether a validated pre-auth proxy is currently active.
    pub proxy_active: bool,
}

/// Helper verifying zero-telemetry and Secret Chat privacy invariants.
pub struct PrivacyAudit;

impl PrivacyAudit {
    /// Verifies that `policy` is valid and refuses automatic Secret Chat plaintext downloads.
    pub fn verify_network_policy(policy: &NetworkPolicy) -> Result<(), SecurityError> {
        policy.validate()?;
        if policy.auto_download_secret_media {
            return Err(SecurityError::PrivacyViolation(
                "auto_download_secret_media must remain disabled to protect Secret Chat media"
                    .to_string(),
            ));
        }
        Ok(())
    }

    /// Verifies that every required zero-telemetry startup option is present and set to `true`.
    pub fn verify_tdlib_options(options: &BTreeMap<String, bool>) -> Result<(), SecurityError> {
        for &required in REQUIRED_PRIVACY_OPTIONS {
            match options.get(required) {
                Some(true) => {}
                Some(false) => {
                    return Err(SecurityError::PrivacyViolation(format!(
                        "required privacy option '{required}' must be true"
                    )));
                }
                None => {
                    return Err(SecurityError::PrivacyViolation(format!(
                        "required privacy option '{required}' is missing"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Rejects outbound telemetry RPC method names before dispatch.
    pub fn verify_outbound_method(method_name: &str) -> Result<(), SecurityError> {
        let trimmed = method_name.trim();
        if trimmed.is_empty() {
            return Err(SecurityError::PrivacyViolation(
                "outbound RPC method name must not be empty".to_string(),
            ));
        }
        if trimmed.ends_with("ApplicationLogEvent") || trimmed == "addLogMessage" {
            return Err(SecurityError::PrivacyViolation(format!(
                "telemetry RPC method '{trimmed}' is forbidden"
            )));
        }
        Ok(())
    }

    /// Runs the complete startup privacy audit across network policy and TDLib options.
    pub fn audit_startup(
        policy: &NetworkPolicy,
        tdlib_options: &BTreeMap<String, bool>,
    ) -> Result<PrivacyAuditReport, SecurityError> {
        Self::verify_network_policy(policy)?;
        Self::verify_tdlib_options(tdlib_options)?;
        Ok(PrivacyAuditReport {
            zero_telemetry_verified: true,
            secret_media_protected: !policy.auto_download_secret_media,
            kill_switch_active: policy.kill_switch_enabled,
            proxy_active: policy.active_proxy().is_some(),
        })
    }
}
