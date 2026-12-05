//! Typed TDLib 1.8.71 schema covering authentication, chats, secret chats,
//! forums, bot threaded mode, channels, sponsored messages, messaging, and updates.

pub mod auth;
pub mod chat;
pub mod content;
pub mod entities;
pub mod forum;
pub mod message;
pub mod updates;

pub use auth::{AuthorizationState, TdlibParameters};
pub use chat::{
    Chat, ChatFolderInfo, ChatList, ChatNotificationSettings, ChatPosition, ChatType,
    ConnectionState, FileInfo,
};
pub use content::MessageContent;
pub use entities::{
    FormattedText, InlineKeyboardButton, ReplyMarkup, RichMessageBlock, TextEntity, TextEntityType,
};
pub use forum::{ForumTopicInfo, SecretChat, SecretChatState, SponsoredMessage, UserTypeBot};
pub use message::{
    DraftMessage, Message, MessageReaction, MessageSender, PendingTextMessage, PollData, PollOption,
};
pub use updates::TdUpdate;

use serde_json::Value;

/// Parses a TDLib 64-bit integer that may arrive either as a JSON number or string.
pub(crate) fn json_i64(value: Option<&Value>) -> Option<i64> {
    let v = value?;
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
}

/// Parses a TDLib 32-bit integer from a JSON number or string.
pub(crate) fn json_i32(value: Option<&Value>) -> Option<i32> {
    json_i64(value).and_then(|n| i32::try_from(n).ok())
}

/// Parses a TDLib string field, defaulting to an empty string when absent.
pub(crate) fn json_string(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Parses a TDLib boolean field, defaulting to `false` when absent.
pub(crate) fn json_bool(value: Option<&Value>) -> bool {
    value.and_then(Value::as_bool).unwrap_or(false)
}
