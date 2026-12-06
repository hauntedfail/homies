//! UI-agnostic, UniFFI-ready domain engine for Homies uniting Telegram chats,
//! End-to-End Encrypted Secret Chats, Forum & Bot Topics, unmodified Channel Sponsored Messages,
//! flicker-free `<tg-thinking>` drafts, encrypted SQLite indexing, and Dual-Plane Agent View.

pub mod drafts;
pub mod dto;
mod dto_commands;
mod dto_views;
pub mod engine;
mod engine_auth_chats;
mod engine_hermes;
mod engine_media;
mod engine_messaging;
mod engine_secret_topics;
pub mod error;
pub mod secret_chat;
pub mod state;
mod state_hermes;
mod state_tdlib;
pub mod store;
pub mod topics;

pub use homies_hermes;
pub use homies_security;
pub use homies_tdlib;

pub use drafts::{parse_tg_thinking, DraftCoalescer, ParsedThinking};
pub use dto::{
    AccountView, AgentSessionView, AgentToolEventView, AppStateSnapshot, ChatSummary, CoreCommand,
    CoreEvent, DraftStreamView, DualPlaneHealth, MediaFileView, MediaSendKind,
    SecretChatFingerprint, SponsoredMessageView, TopicView,
};
pub use engine::HomiesEngine;
pub use error::{CoreError, CoreResult};
pub use secret_chat::{
    compute_fingerprint, compute_fingerprint_from_encoded, SecretMediaGuard, SINGLE_DEVICE_NOTICE,
};
pub use state::{AccountRecord, AppState, ChatRecord, MAX_VIEWPORT_MESSAGES};
pub use state_hermes::AgentPlaneState;
pub use state_tdlib::summarize_chat;
pub use store::{LocalIndexStore, StoredAccount};
pub use topics::{TopicManager, GENERAL_TOPIC_ID};

/// Target TDLib version enforced by the core engine.
pub const CORE_TDLIB_VERSION: &str = homies_tdlib::TDLIB_TARGET_VERSION;
