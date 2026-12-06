//! UniFFI-ready command, event, and view DTOs for `homies-core`.

use homies_hermes::ServerPromptRequest;
use homies_tdlib::{AuthorizationState, Message, SecretChat};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::dto_commands::{CoreCommand, MediaSendKind};
pub use crate::dto_views::{
    AccountView, AgentSessionView, AgentToolEventView, AppStateSnapshot, ChatSummary,
    DraftStreamView, DualPlaneHealth, MediaFileView, SecretChatFingerprint, SponsoredMessageView,
    TopicView,
};

/// Typed domain events broadcast from [`crate::HomiesEngine`] to UI subscribers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CoreEvent {
    /// Full state snapshot emitted after coarse state transitions or `GetSnapshot`.
    StateUpdated { snapshot: Box<AppStateSnapshot> },
    /// Active Telegram account changed.
    AccountSwitched { account_id: String },
    /// TDLib authorization state changed for an account.
    AuthStateChanged {
        account_id: String,
        state: AuthorizationState,
    },
    /// Single chat metadata summary changed.
    ChatUpdated { chat: ChatSummary },
    /// Bounded viewport message list updated for a chat.
    MessagesUpdated {
        chat_id: i64,
        messages: Vec<Message>,
        has_more_history: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        oldest_message_id: Option<i64>,
    },
    /// Secret Chat handshake or lifecycle state changed.
    SecretChatUpdated { secret_chat: SecretChat },
    /// Visual 4x4 grid and hex key fingerprint is ready for verification.
    SecretFingerprintReady {
        secret_chat_id: i32,
        fingerprint: SecretChatFingerprint,
    },
    /// Forum or Bot Threaded Mode topic created, updated, or deleted.
    TopicUpdated { chat_id: i64, topic: TopicView },
    /// Bot Threaded Mode chat degraded cleanly to flat chat after `BOT_TOPIC_WRONG_HOME`.
    BotTopicDegraded { chat_id: i64, reason: String },
    /// Official unmodified Channel Sponsored Messages loaded (ToS 3.3).
    SponsoredMessagesLoaded {
        chat_id: i64,
        messages: Vec<SponsoredMessageView>,
    },
    /// Flicker-free streaming draft updated in place.
    DraftStreamUpdated { draft: DraftStreamView },
    /// Local media file download or Secret Chat vault state updated.
    MediaUpdated { file: MediaFileView },
    /// Plane B Hermes Agent session state updated (deltas, tools, status, profiles, subagents).
    AgentPlaneUpdated { session: Box<AgentSessionView> },
    /// Interactive `srq-<n>` approval/clarify/sudo/secret prompt arrived from Hermes.
    AgentPromptReceived {
        agent_id: String,
        request: ServerPromptRequest,
    },
    /// Isolated error on Plane B (Hermes) — Plane A remains unaffected.
    AgentError {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_id: Option<String>,
        message: String,
    },
    /// Isolated error on Plane A (Telegram) — Plane B remains unaffected.
    TelegramError {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat_id: Option<i64>,
        message: String,
    },
    /// Local SQLite index was salvaged from corruption via `PRAGMA quick_check`.
    IndexSalvaged { path: String, reason: String },
    /// Generic command acknowledgement carrying correlation ID and structured detail.
    CommandAck {
        command: String,
        correlation_id: String,
        detail: Value,
    },
}
