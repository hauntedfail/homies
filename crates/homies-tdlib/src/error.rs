//! Error types for TDLib FFI loading, transport, and API responses.

use serde_json::Value;
use thiserror::Error;

/// Unified error type returned by TDLib FFI, transport, and client operations.
#[derive(Debug, Error)]
pub enum TdError {
    /// Failed to dynamically load the `tdjson` shared library from disk.
    #[error("failed to load tdjson library: {0}")]
    LibraryLoad(String),

    /// Required C ABI symbol was missing from the loaded `tdjson` library.
    #[error("missing tdjson symbol `{symbol}`: {detail}")]
    SymbolMissing {
        /// Exact C symbol name that failed to resolve.
        symbol: &'static str,
        /// Platform loader error detail.
        detail: String,
    },

    /// JSON serialization or deserialization failed.
    #[error("invalid TDLib JSON payload: {0}")]
    InvalidJson(#[from] serde_json::Error),

    /// Underlying transport or receive loop is closed.
    #[error("TDLib transport is closed")]
    TransportClosed,

    /// Timed out waiting for a correlated `@extra` response from TDLib.
    #[error("TDLib request timed out")]
    Timeout,

    /// Standard TDLib error response (`@type = "error"`).
    #[error("TDLib API error {code}: {message}")]
    ApiError {
        /// Numeric TDLib error code (often HTTP-like, e.g. 400, 404, 429).
        code: i32,
        /// Human-readable error message from TDLib or Telegram servers.
        message: String,
    },

    /// Dedicated recoverable error when sending to a Bot Threaded Mode chat
    /// without an active topic thread (`BOT_TOPIC_WRONG_HOME`).
    #[error("bot forum topic mismatch in chat {chat_id}: {message}")]
    BotTopicWrongHome {
        /// Chat identifier where a new bot topic must be created or selected.
        chat_id: i64,
        /// Original TDLib error message.
        message: String,
    },

    /// Request string contained an interior NUL byte and could not cross C FFI.
    #[error("TDLib JSON payload contained an interior NUL byte")]
    NullByte,
}

impl TdError {
    /// Constructs a [`TdError`] from a TDLib error code and message, promoting
    /// `BOT_TOPIC_WRONG_HOME` into a dedicated recoverable variant.
    pub fn from_tdlib_error(code: i32, message: impl Into<String>, chat_id: Option<i64>) -> Self {
        let message = message.into();
        if message.contains("BOT_TOPIC_WRONG_HOME") {
            Self::BotTopicWrongHome {
                chat_id: chat_id.unwrap_or(0),
                message,
            }
        } else {
            Self::ApiError { code, message }
        }
    }

    /// Inspects a decoded TDLib JSON value and returns `Err` if its `@type` is `"error"`.
    pub fn check_response(value: &Value, chat_id: Option<i64>) -> Result<(), Self> {
        if value.get("@type").and_then(Value::as_str) == Some("error") {
            let code = value
                .get("code")
                .and_then(Value::as_i64)
                .unwrap_or(0) as i32;
            let message = value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("unknown TDLib error")
                .to_string();
            return Err(Self::from_tdlib_error(code, message, chat_id));
        }
        Ok(())
    }

    /// Returns true if this error indicates a Bot Threaded Mode topic home mismatch.
    pub fn is_bot_topic_wrong_home(&self) -> bool {
        matches!(self, Self::BotTopicWrongHome { .. })
    }
}
