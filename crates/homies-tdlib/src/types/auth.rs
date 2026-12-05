//! Authentication state machine and TDLib parameter definitions.

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// TDLib authorization lifecycle state reported via `updateAuthorizationState`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AuthorizationState {
    /// TDLib is awaiting `setTdlibParameters`.
    WaitTdlibParameters,
    /// TDLib is awaiting a phone number or QR code login initiation.
    WaitPhoneNumber,
    /// TDLib is awaiting QR scan confirmation on another authenticated device.
    WaitOtherDeviceConfirmation {
        /// Deep link (`tg://login?token=...`) encoded into the login QR code.
        link: String,
    },
    /// TDLib is awaiting the login verification code.
    WaitCode,
    /// TDLib is awaiting the user's two-step cloud password.
    WaitPassword {
        /// Optional password hint configured by the user.
        password_hint: String,
        /// Whether a recovery email address is configured on the account.
        has_recovery_email_address: bool,
    },
    /// Authorization completed; normal Telegram operations are allowed.
    Ready,
    /// Account is currently logging out.
    LoggingOut,
    /// TDLib client instance is closing databases.
    Closing,
    /// TDLib client instance is fully closed and cannot be reused.
    Closed,
}

impl AuthorizationState {
    /// Parses a TDLib `authorizationState*` JSON object into [`AuthorizationState`].
    pub fn from_json(value: &Value) -> Option<Self> {
        let kind = value.get("@type").and_then(Value::as_str)?;
        match kind {
            "authorizationStateWaitTdlibParameters" => Some(Self::WaitTdlibParameters),
            "authorizationStateWaitPhoneNumber" => Some(Self::WaitPhoneNumber),
            "authorizationStateWaitOtherDeviceConfirmation" => {
                let link = value
                    .get("link")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                Some(Self::WaitOtherDeviceConfirmation { link })
            }
            "authorizationStateWaitCode" => Some(Self::WaitCode),
            "authorizationStateWaitPassword" => {
                let password_hint = value
                    .get("password_hint")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let has_recovery_email_address = value
                    .get("has_recovery_email_address")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                Some(Self::WaitPassword {
                    password_hint,
                    has_recovery_email_address,
                })
            }
            "authorizationStateReady" => Some(Self::Ready),
            "authorizationStateLoggingOut" => Some(Self::LoggingOut),
            "authorizationStateClosing" => Some(Self::Closing),
            "authorizationStateClosed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// Parameters supplied to TDLib's `setTdlibParameters` request.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdlibParameters {
    /// Directory where TDLib stores its encrypted SQLite database.
    pub database_directory: String,
    /// Directory where TDLib stores temporary downloaded media files.
    pub files_directory: String,
    /// Base64-encoded database encryption key passed to TDLib.
    pub database_encryption_key: String,
    /// Enables caching of file metadata in the local database.
    pub use_file_database: bool,
    /// Enables caching of chat and user metadata.
    pub use_chat_info_database: bool,
    /// Enables caching of messages locally.
    pub use_message_database: bool,
    /// Enables End-to-End Encrypted Secret Chats support.
    pub use_secret_chats: bool,
    /// Telegram application API ID.
    pub api_id: i32,
    /// Telegram application API hash.
    pub api_hash: String,
    /// IETF language tag of the user's system.
    pub system_language_code: String,
    /// Device model reported during Telegram session registration.
    pub device_model: String,
    /// Application semantic version string.
    pub application_version: String,
}

impl fmt::Debug for TdlibParameters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TdlibParameters")
            .field("database_directory", &self.database_directory)
            .field("files_directory", &self.files_directory)
            .field("database_encryption_key", &"[REDACTED]")
            .field("use_file_database", &self.use_file_database)
            .field("use_chat_info_database", &self.use_chat_info_database)
            .field("use_message_database", &self.use_message_database)
            .field("use_secret_chats", &self.use_secret_chats)
            .field("api_id", &self.api_id)
            .field("api_hash", &"[REDACTED]")
            .field("system_language_code", &self.system_language_code)
            .field("device_model", &self.device_model)
            .field("application_version", &self.application_version)
            .finish()
    }
}

impl TdlibParameters {
    /// Serializes these parameters into a TDLib `setTdlibParameters` JSON request.
    pub fn to_tdlib_json(&self) -> Value {
        json!({
            "@type": "setTdlibParameters",
            "use_test_dc": false,
            "database_directory": self.database_directory,
            "files_directory": self.files_directory,
            "database_encryption_key": self.database_encryption_key,
            "use_file_database": self.use_file_database,
            "use_chat_info_database": self.use_chat_info_database,
            "use_message_database": self.use_message_database,
            "use_secret_chats": self.use_secret_chats,
            "api_id": self.api_id,
            "api_hash": self.api_hash,
            "system_language_code": self.system_language_code,
            "device_model": self.device_model,
            "application_version": self.application_version,
        })
    }
}
