//! Direct TDLib 1.8.71 (`tdjson`) FFI transport, zero-telemetry startup policy,
//! and typed chat / Secret Chat / Forum / Bot Threaded Mode / Channel schema.

pub mod client;
mod client_messaging;
mod client_topics;
pub mod error;
pub mod ffi;
pub mod privacy;
pub mod transport;
pub mod types;

/// Pinned upstream TDLib version targeted by this crate.
pub const TDLIB_TARGET_VERSION: &str = "1.8.71";

pub use client::{CallbackQueryAnswer, SendTextOptions, TdClient};
pub use error::TdError;
pub use ffi::{ResponseCorrelator, TdJsonLibrary, TdJsonTransport, DEFAULT_REQUEST_TIMEOUT};
pub use privacy::{
    build_bool_option_request, build_network_type_none_request, build_privacy_startup_requests,
    PrivacyStartupConfig, TdProxyRequest, TdProxyType,
};
pub use transport::{MockTdTransport, TdTransport, DEFAULT_UPDATE_CHANNEL_CAPACITY};
pub use types::{
    AuthorizationState, Chat, ChatFolderInfo, ChatList, ChatNotificationSettings, ChatPosition,
    ChatType, ConnectionState, DraftMessage, FileInfo, FormattedText, ForumTopicInfo,
    InlineKeyboardButton, Message, MessageContent, MessageReaction, MessageSender,
    PendingTextMessage, PollData, PollOption, ReplyMarkup, RichMessageBlock, SecretChat,
    SecretChatState, SponsoredMessage, TdUpdate, TdlibParameters, TextEntity, TextEntityType,
    UserTypeBot,
};
