//! Pre-authentication privacy hardening and proxy configuration builders for TDLib.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Proxy protocol variants supported by TDLib's `addProxy` request.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TdProxyType {
    /// SOCKS5 proxy with optional username and password credentials.
    Socks5 {
        /// Optional SOCKS5 username (empty string when unauthenticated).
        #[serde(default)]
        username: String,
        /// Optional SOCKS5 password (empty string when unauthenticated).
        #[serde(default)]
        password: String,
    },
    /// HTTP/HTTPS proxy with optional credentials and HTTP-only toggle.
    Http {
        /// Optional HTTP proxy username.
        #[serde(default)]
        username: String,
        /// Optional HTTP proxy password.
        #[serde(default)]
        password: String,
        /// When true, restrict proxy usage to plain HTTP requests only.
        #[serde(default)]
        http_only: bool,
    },
    /// Telegram MTProto proxy with hexadecimal or base64 secret.
    Mtproto {
        /// MTProto proxy secret string.
        secret: String,
    },
}

impl fmt::Debug for TdProxyType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks5 { username, password } => f
                .debug_struct("Socks5")
                .field("username", username)
                .field(
                    "password",
                    &if password.is_empty() {
                        ""
                    } else {
                        "[REDACTED]"
                    },
                )
                .finish(),
            Self::Http {
                username,
                password,
                http_only,
            } => f
                .debug_struct("Http")
                .field("username", username)
                .field(
                    "password",
                    &if password.is_empty() {
                        ""
                    } else {
                        "[REDACTED]"
                    },
                )
                .field("http_only", http_only)
                .finish(),
            Self::Mtproto { .. } => f
                .debug_struct("Mtproto")
                .field("secret", &"[REDACTED]")
                .finish(),
        }
    }
}

/// Request parameters for registering a TDLib proxy before authentication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdProxyRequest {
    /// Proxy server hostname or IP address.
    pub server: String,
    /// Proxy server TCP port.
    pub port: u16,
    /// Whether TDLib should immediately enable this proxy.
    pub enable: bool,
    /// Proxy protocol configuration.
    pub proxy_type: TdProxyType,
}

impl TdProxyRequest {
    /// Converts this proxy specification into a TDLib `addProxy` JSON request.
    pub fn to_tdlib_json(&self) -> Value {
        let type_obj = match &self.proxy_type {
            TdProxyType::Socks5 { username, password } => json!({
                "@type": "proxyTypeSocks5",
                "username": username,
                "password": password,
            }),
            TdProxyType::Http {
                username,
                password,
                http_only,
            } => json!({
                "@type": "proxyTypeHttp",
                "username": username,
                "password": password,
                "http_only": http_only,
            }),
            TdProxyType::Mtproto { secret } => json!({
                "@type": "proxyTypeMtproto",
                "secret": secret,
            }),
        };

        json!({
            "@type": "addProxy",
            "server": self.server,
            "port": i32::from(self.port),
            "enable": self.enable,
            "type": type_obj,
        })
    }
}

/// Zero-telemetry startup configuration applied to TDLib before authentication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivacyStartupConfig {
    /// Optional proxy configured before any Telegram DC connection is attempted.
    pub proxy: Option<TdProxyRequest>,
    /// When true, forces TDLib into `networkTypeNone` so zero packets leave the host.
    pub kill_switch: bool,
    /// Disables in-memory network usage statistics collection.
    pub disable_network_statistics: bool,
    /// Disables persistent disk storage of network usage statistics.
    pub disable_persistent_network_statistics: bool,
    /// Disables top-chat ranking computation and persistence.
    pub disable_top_chats: bool,
    /// Prevents automatic fetching of inline media thumbnails.
    pub ignore_inline_thumbnails: bool,
    /// Ignores remote file names when choosing local storage paths.
    pub ignore_file_names: bool,
    /// Enables Perfect Forward Secrecy (temporary authorization keys).
    pub use_pfs: bool,
    /// Enables automatic background storage optimization and cache pruning.
    pub use_storage_optimizer: bool,
}

impl Default for PrivacyStartupConfig {
    fn default() -> Self {
        Self {
            proxy: None,
            kill_switch: false,
            disable_network_statistics: true,
            disable_persistent_network_statistics: true,
            disable_top_chats: true,
            ignore_inline_thumbnails: true,
            ignore_file_names: true,
            use_pfs: true,
            use_storage_optimizer: true,
        }
    }
}

impl PrivacyStartupConfig {
    /// Creates a hardened startup configuration with optional pre-auth proxy and kill-switch.
    pub fn new(proxy: Option<TdProxyRequest>, kill_switch: bool) -> Self {
        Self {
            proxy,
            kill_switch,
            ..Self::default()
        }
    }

    /// Builds the ordered sequence of TDLib JSON requests to execute prior to authentication.
    pub fn build_requests(&self) -> Vec<Value> {
        let mut requests = Vec::with_capacity(9);

        if self.kill_switch {
            requests.push(build_network_type_none_request());
        }

        let boolean_options = [
            (
                "disable_network_statistics",
                self.disable_network_statistics,
            ),
            (
                "disable_persistent_network_statistics",
                self.disable_persistent_network_statistics,
            ),
            ("disable_top_chats", self.disable_top_chats),
            ("ignore_inline_thumbnails", self.ignore_inline_thumbnails),
            ("ignore_file_names", self.ignore_file_names),
            ("use_pfs", self.use_pfs),
            ("use_storage_optimizer", self.use_storage_optimizer),
        ];

        for (name, value) in boolean_options {
            requests.push(build_bool_option_request(name, value));
        }

        if let Some(proxy) = &self.proxy {
            requests.push(proxy.to_tdlib_json());
        }

        requests
    }
}

/// Builds the mandatory zero-telemetry pre-auth request sequence for TDLib.
///
/// Always configures:
/// - `disable_network_statistics = true`
/// - `disable_persistent_network_statistics = true`
/// - `disable_top_chats = true`
/// - `ignore_inline_thumbnails = true`
/// - `ignore_file_names = true`
/// - `use_pfs = true`
/// - `use_storage_optimizer = true`
///
/// Additionally emits `setNetworkType(networkTypeNone)` when `kill_switch` is enabled
/// and `addProxy` when a proxy is provided.
pub fn build_privacy_startup_requests(
    proxy: Option<&TdProxyRequest>,
    kill_switch: bool,
) -> Vec<Value> {
    PrivacyStartupConfig::new(proxy.cloned(), kill_switch).build_requests()
}

/// Builds a single TDLib `setOption` request for a boolean option.
pub fn build_bool_option_request(name: &str, value: bool) -> Value {
    json!({
        "@type": "setOption",
        "name": name,
        "value": {
            "@type": "optionValueBoolean",
            "value": value,
        }
    })
}

/// Builds a TDLib `setNetworkType` request disabling all network activity.
pub fn build_network_type_none_request() -> Value {
    json!({
        "@type": "setNetworkType",
        "type": {
            "@type": "networkTypeNone"
        }
    })
}
