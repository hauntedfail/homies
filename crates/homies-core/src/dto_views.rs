//! Serializable UniFFI-ready view structs for `homies-core` state snapshots and events.

use std::collections::BTreeMap;

use homies_hermes::{ProfileInfo, ServerPromptRequest, SubagentInfo};
use homies_tdlib::{
    AuthorizationState, ChatFolderInfo, ChatList, ChatPosition, ChatType, ConnectionState,
    Message, RichMessageBlock, SecretChat, SponsoredMessage,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Public account summary exposed to UI layers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountView {
    /// Stable local account identifier (UUID or caller-specified label).
    pub id: String,
    /// Human-readable display label for the account rail.
    pub display_name: String,
    /// Optional masked or raw phone hint stored encrypted in local index.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_hint: Option<String>,
    /// Current TDLib authorization lifecycle state.
    pub auth_state: AuthorizationState,
    /// Current TDLib network connection state.
    pub connection_state: ConnectionState,
    /// True if this account is currently selected in the engine.
    pub is_active: bool,
}

/// Flattened, UI-ready summary of a Telegram chat or Secret Chat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatSummary {
    /// Unique TDLib chat identifier.
    pub id: i64,
    /// Chat category (private, basic group, supergroup/channel/forum, secret).
    pub chat_type: ChatType,
    /// Chat display title.
    pub title: String,
    /// Unread incoming message count.
    pub unread_count: i32,
    /// Short preview string of the newest message when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_message_preview: Option<String>,
    /// Unix timestamp of the newest message when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_message_date: Option<i32>,
    /// True if pinned in its primary list.
    pub is_pinned: bool,
    /// True if currently placed in the Archive list.
    pub is_archived: bool,
    /// Active notification mute duration in seconds.
    pub mute_for: i32,
    /// Active auto-delete / self-destruct TTL in seconds (`0` when disabled).
    pub message_auto_delete_time: i32,
    /// True when this chat should render as a forum or Bot Threaded Mode topic list.
    pub view_as_topics: bool,
    /// True when this chat is an End-to-End Encrypted Secret Chat.
    pub is_secret: bool,
    /// Underlying `secret_chat_id` when `is_secret` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret_chat_id: Option<i32>,
    /// TDLib positions across chat lists and custom folders.
    #[serde(default)]
    pub positions: Vec<ChatPosition>,
    /// Active local or synced composer draft text, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_text: Option<String>,
}

/// Visual and hexadecimal End-to-End Encryption key fingerprint for a Secret Chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretChatFingerprint {
    /// Grouped uppercase hexadecimal digest (`XXXX XXXX ...`).
    pub hex_grouped: String,
    /// Deterministic 4x4 visual grid palette indices in range `0..=3`.
    pub grid_4x4: [[u8; 4]; 4],
    /// Byte length of the underlying key hash material used for display.
    pub key_byte_len: usize,
    /// Mandatory notice reminding the user that Secret Chats are bound to this single device.
    pub single_device_notice: String,
}

/// View of a single Supergroup Forum or Bot Threaded Mode topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicView {
    /// Owning chat identifier.
    pub chat_id: i64,
    /// Thread identifier (`1` is the non-deletable General topic).
    pub message_thread_id: i64,
    /// Topic display name.
    pub name: String,
    /// Optional custom emoji icon identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_custom_emoji_id: Option<i64>,
    /// True for the non-deletable General topic (`id == 1`).
    pub is_general: bool,
    /// True when the topic is closed.
    pub is_closed: bool,
    /// True when the topic is pinned.
    pub is_pinned: bool,
    /// True when the General topic is hidden.
    pub is_hidden: bool,
    /// True when deletion has been confirmed or inferred from `updateDeleteMessages`.
    pub is_deleted: bool,
}

/// Flicker-free streaming draft state coalesced from `updatePendingTextMessage` and `RichMessage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftStreamView {
    /// Owning chat identifier.
    pub chat_id: i64,
    /// Forum or bot topic identifier (`0` when unthreaded).
    pub forum_topic_id: i64,
    /// Active streaming draft identifier.
    pub draft_id: i64,
    /// Full unparsed raw text coalesced so far.
    pub raw_text: String,
    /// Extracted `<tg-thinking>` reasoning text, if present.
    pub thinking_text: String,
    /// User-visible body text with `<tg-thinking>` blocks stripped cleanly.
    pub visible_text: String,
    /// True while a streaming `<tg-thinking>` tag is currently open and receiving tokens.
    pub thinking_open: bool,
    /// Optional structured TDLib 1.8.71 `RichMessage` blocks updated in place.
    #[serde(default)]
    pub rich_blocks: Vec<RichMessageBlock>,
    /// Monotonic revision counter incremented only when content actually advances.
    pub revision: u64,
}

/// Unmodified official Telegram Channel Sponsored Message view (Telegram API ToS 3.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SponsoredMessageView {
    /// Broadcast channel chat identifier.
    pub chat_id: i64,
    /// Verbatim unmodified `SponsoredMessage` payload from TDLib.
    pub message: SponsoredMessage,
    /// True after impression/click reporting has been recorded.
    pub viewed: bool,
}

/// Timeline entry for a single Hermes tool invocation on Plane B.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentToolEventView {
    /// Unique tool call identifier.
    pub call_id: String,
    /// Invoked tool name.
    pub name: String,
    /// Tool arguments JSON payload.
    pub arguments: Value,
    /// Tool output JSON payload once completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Value>,
    /// True when the tool returned an error result.
    pub is_error: bool,
    /// True once `tool.result` has been received.
    pub completed: bool,
}

/// Live state for a single Hermes Agent endpoint on Plane B.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentSessionView {
    /// Unique endpoint identifier from `FleetRegistry`.
    pub agent_id: String,
    /// Human-readable agent name.
    pub display_name: String,
    /// Base HTTP(S) gateway URL.
    pub base_http_url: String,
    /// Optional configured Hermes profile name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// Optional role tag (for example `coordinator` or `researcher`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_tag: Option<String>,
    /// True if enabled in the fleet registry.
    pub enabled: bool,
    /// True while the direct WebSocket connection to this agent is active.
    pub connected: bool,
    /// Active gateway session identifier reported by `gateway.ready`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Remote Hermes gateway version reported by `gateway.ready`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_version: Option<String>,
    /// Active run identifier when streaming.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_run_id: Option<String>,
    /// Latest run status label (`started`, `completed`, `failed`, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_status: Option<String>,
    /// Coalesced live `thinking.delta` buffer for the active run.
    pub streaming_thinking: String,
    /// Coalesced live `message.delta` buffer for the active run.
    pub streaming_text: String,
    /// Chronological tool call/result timeline for the active session.
    #[serde(default)]
    pub tool_events: Vec<AgentToolEventView>,
    /// Pending interactive `srq-<n>` approval/clarify/sudo/secret prompts.
    #[serde(default)]
    pub pending_prompts: Vec<ServerPromptRequest>,
    /// Cached Hermes profiles returned by `profiles.list`.
    #[serde(default)]
    pub profiles: Vec<ProfileInfo>,
    /// Cached subagent records returned by `subagent.list`.
    #[serde(default)]
    pub subagents: Vec<SubagentInfo>,
    /// Most recent Plane B error scoped to this agent, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

/// Local download and Secret Chat vault state for a TDLib media file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaFileView {
    /// TDLib file identifier referenced by message content.
    pub file_id: i32,
    /// Local path inside TDLib's managed files directory (never set for Secret Chat vaulted media).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    /// Vault entry identifier when sealed inside `MediaVault` for a Secret Chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault_media_id: Option<String>,
    /// Optional MIME type hint for rendering or decrypted blob construction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Total file size in bytes when known.
    pub size: i64,
    /// Bytes downloaded locally so far.
    pub downloaded_size: i64,
    /// True while TDLib is actively downloading this file.
    pub is_downloading_active: bool,
    /// True once the file is downloaded (or sealed into the Secret Chat vault).
    pub is_downloading_completed: bool,
}

/// Independent health telemetry for Plane A (Telegram TDLib) and Plane B (Hermes WS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DualPlaneHealth {
    /// True when Plane A TDLib connection state is `Ready`.
    pub telegram_connected: bool,
    /// Current Plane A TDLib connection state.
    pub telegram_state: ConnectionState,
    /// Most recent isolated Plane A error message, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telegram_last_error: Option<String>,
    /// Number of Plane B Hermes agents currently connected.
    pub hermes_connected_agents: usize,
    /// Total number of registered Plane B Hermes agents.
    pub hermes_total_agents: usize,
    /// Most recent isolated Plane B error message, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hermes_last_error: Option<String>,
    /// True when the pre-auth network kill-switch is engaged.
    pub kill_switch_enabled: bool,
    /// True when a validated pre-auth proxy is active.
    pub proxy_active: bool,
}

/// Complete immutable snapshot of the UI-agnostic domain engine state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppStateSnapshot {
    /// True when the application is passcode-locked and secret media has been purged.
    pub locked: bool,
    /// Identifier of the currently selected Telegram account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_account_id: Option<String>,
    /// Registered accounts for multi-account switching.
    pub accounts: Vec<AccountView>,
    /// Currently selected chat list or custom folder.
    pub selected_chat_list: ChatList,
    /// Custom Telegram chat folders.
    pub folders: Vec<ChatFolderInfo>,
    /// Known chat summaries ordered deterministically.
    pub chats: Vec<ChatSummary>,
    /// Currently open chat identifier, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_chat_id: Option<i64>,
    /// Bounded viewport message window (`<= 100` messages) for `open_chat_id`.
    pub open_chat_messages: Vec<Message>,
    /// True when older history may be paged using `open_chat_oldest_message_id`.
    pub open_chat_has_more: bool,
    /// Pagination cursor for `LoadMoreHistory` (oldest loaded message ID).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_chat_oldest_message_id: Option<i64>,
    /// Known End-to-End Encrypted Secret Chats.
    pub secret_chats: Vec<SecretChat>,
    /// Computed key fingerprints keyed by `secret_chat_id`.
    pub secret_fingerprints: BTreeMap<i32, SecretChatFingerprint>,
    /// Forum and Bot Threaded Mode topics keyed by `chat_id`.
    pub topics: BTreeMap<i64, Vec<TopicView>>,
    /// Bot chats degraded gracefully to flat mode after `BOT_TOPIC_WRONG_HOME`.
    pub degraded_bot_chats: Vec<i64>,
    /// Unmodified Channel Sponsored Messages keyed by channel `chat_id`.
    pub sponsored_messages: BTreeMap<i64, Vec<SponsoredMessageView>>,
    /// Active flicker-free streaming drafts.
    pub draft_streams: Vec<DraftStreamView>,
    /// Local media download and Secret Chat vault state keyed by `file_id`.
    #[serde(default)]
    pub media_files: BTreeMap<i32, MediaFileView>,
    /// Plane B Hermes Agent fleet session views.
    pub agents: Vec<AgentSessionView>,
    /// Independent Plane A and Plane B health indicators.
    pub health: DualPlaneHealth,
    /// True if the local encrypted index had to be salvaged from corruption on startup.
    pub salvaged_from_corruption: bool,
}
