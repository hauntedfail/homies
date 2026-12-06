//! UniFFI-ready command DTOs dispatched into [`crate::HomiesEngine`].

use std::fmt;

use homies_hermes::AgentEndpoint;
use homies_security::ProxyConfig;
use homies_tdlib::{ChatList, FormattedText, PrivacyStartupConfig, TextEntity};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Media attachment kind supported by [`CoreCommand::SendMedia`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSendKind {
    Photo,
    Video,
    Document,
}

/// Typed commands dispatched from any UI shell into [`crate::HomiesEngine`].
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum CoreCommand {
    // --- Auth & Multi-Account ---
    /// Registers a new local account profile with an isolated keystore DB key.
    AddAccount {
        #[serde(default)]
        account_id: Option<String>,
        display_name: String,
        #[serde(default)]
        phone_hint: Option<String>,
    },
    /// Switches the active account context and reloads its encrypted chat index.
    SwitchAccount { account_id: String },
    /// Starts Telegram QR code login (`requestQrCodeAuthentication`).
    RequestQrLogin {
        #[serde(default)]
        other_user_ids: Vec<i64>,
    },
    /// Submits a phone number for authentication (`setAuthenticationPhoneNumber`).
    SetAuthPhone { phone_number: String },
    /// Submits the Telegram login verification code (`checkAuthenticationCode`).
    SubmitAuthCode { code: String },
    /// Submits the account's two-step cloud password (`checkAuthenticationPassword`).
    SubmitAuthPassword { password: String },
    /// Terminates the active Telegram session and wipes vaulted secret media.
    Logout,
    /// Enrolls or rotates the persisted Argon2id passcode wrap used by lock/unlock.
    SetPasscode { passcode: String },
    /// Locks the application and securely wipes all vaulted Secret Chat media.
    LockApp,
    /// Unlocks the application after verifying the Argon2id-wrapped passcode.
    UnlockWithPasscode { passcode: String },

    // --- Pre-Auth Privacy & Network Policy ---
    /// Validates and installs a pre-auth SOCKS5, HTTP, or MTProto proxy.
    AddProxy { proxy: ProxyConfig },
    /// Engages or disengages the pre-auth network kill-switch (`networkTypeNone`).
    SetKillSwitch { enabled: bool },
    /// Applies a full zero-telemetry `PrivacyStartupConfig` to TDLib before auth.
    ConfigurePrivacy { config: PrivacyStartupConfig },

    // --- Chats & Folders ---
    /// Requests a batch of chats for `chat_list` (`loadChats`).
    LoadChats { chat_list: ChatList, limit: i32 },
    /// Opens a chat and loads the bounded initial message viewport (`<= 100`).
    OpenChat { chat_id: i64 },
    /// Pages older messages into the bounded viewport window (`<= 100`).
    LoadMoreHistory {
        chat_id: i64,
        #[serde(default)]
        from_message_id: Option<i64>,
        limit: i32,
    },
    /// Selects the active chat list or custom folder filter.
    SelectFolder { chat_list: ChatList },
    /// Pins or unpins a chat within a chat list (`toggleChatIsPinned`).
    TogglePinChat {
        chat_list: ChatList,
        chat_id: i64,
        is_pinned: bool,
    },
    /// Moves a chat into or out of the Archive list (`addChatToList`).
    ToggleArchiveChat { chat_id: i64, archive: bool },
    /// Configures notification mute settings for a chat.
    SetChatMute {
        chat_id: i64,
        mute_for: i32,
        #[serde(default)]
        use_default_mute_for: bool,
    },
    /// Updates or clears a chat/topic composer draft and persists it encrypted locally.
    SetChatDraft {
        chat_id: i64,
        #[serde(default)]
        message_thread_id: i64,
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        reply_to_message_id: Option<i64>,
    },

    // --- Secret Chats (End-to-End Encrypted) ---
    /// Starts a new End-to-End Encrypted Secret Chat with `user_id`.
    CreateSecretChat { user_id: i64 },
    /// Closes a Secret Chat and securely wipes all vaulted media belonging to it.
    CloseSecretChat {
        secret_chat_id: i32,
        #[serde(default)]
        chat_id: Option<i64>,
    },
    /// Updates per-chat auto-delete / Secret Chat self-destruct TTL.
    SetChatAutoDeleteTime { chat_id: i64, ttl: i32 },
    /// Fetches/computes the visual 4x4 grid and hex key fingerprint for a Secret Chat.
    InspectSecretChatFingerprint { secret_chat_id: i32 },
    /// Seals a TDLib plaintext Secret Chat media file into `MediaVault` and shreds the source file.
    IngestSecretMedia {
        chat_id: i64,
        media_id: String,
        mime_type: String,
        plaintext_path: String,
        #[serde(default)]
        td_file_id: Option<i32>,
    },

    // --- Forum Topics & Bot Threaded Mode ---
    /// Loads topics for a Supergroup Forum or Bot Threaded Mode private chat.
    LoadForumTopics {
        chat_id: i64,
        #[serde(default)]
        query: String,
        limit: i32,
    },
    /// Creates a new topic in a forum or Bot Threaded Mode chat.
    CreateForumTopic {
        chat_id: i64,
        name: String,
        #[serde(default)]
        icon_custom_emoji_id: Option<i64>,
    },
    /// Edits an existing forum or bot topic title and optional icon.
    EditForumTopic {
        chat_id: i64,
        message_thread_id: i64,
        name: String,
        #[serde(default)]
        edit_icon_custom_emoji: bool,
        #[serde(default)]
        icon_custom_emoji_id: Option<i64>,
    },
    /// Opens or closes a forum topic.
    ToggleTopicClosed {
        chat_id: i64,
        message_thread_id: i64,
        is_closed: bool,
    },
    /// Deletes a non-General forum topic (`id == 1` is rejected locally).
    DeleteForumTopic {
        chat_id: i64,
        message_thread_id: i64,
    },

    // --- Channels & Official Sponsored Messages (ToS 3.3) ---
    /// Loads official unmodified Sponsored Messages for a broadcast channel.
    LoadSponsoredMessages { chat_id: i64 },
    /// Records viewing/clicking an official Channel Sponsored Message.
    ViewSponsoredMessage {
        chat_id: i64,
        message_id: i64,
        #[serde(default)]
        is_media_click: bool,
        #[serde(default)]
        from_fullscreen: bool,
    },

    // --- Full Messaging & Search ---
    /// Sends a formatted text message supporting replies, quotes, threads, entities, and scheduling.
    SendText {
        chat_id: i64,
        text: String,
        #[serde(default)]
        entities: Vec<TextEntity>,
        #[serde(default)]
        reply_to_message_id: Option<i64>,
        #[serde(default)]
        quote_text: Option<FormattedText>,
        #[serde(default)]
        message_thread_id: i64,
        #[serde(default)]
        schedule_date: Option<i32>,
        #[serde(default)]
        disable_notification: bool,
    },
    /// Edits the text and entities of an existing message.
    EditMessage {
        chat_id: i64,
        message_id: i64,
        text: String,
        #[serde(default)]
        entities: Vec<TextEntity>,
    },
    /// Deletes messages in a chat and runs topic deletion inference locally.
    DeleteMessages {
        chat_id: i64,
        message_ids: Vec<i64>,
        #[serde(default)]
        revoke: bool,
    },
    /// Forwards one or more messages into `chat_id`.
    ForwardMessages {
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        #[serde(default)]
        send_copy: bool,
        #[serde(default)]
        remove_caption: bool,
    },
    /// Pins or unpins a message in `chat_id`.
    PinMessage {
        chat_id: i64,
        message_id: i64,
        pin: bool,
        #[serde(default)]
        disable_notification: bool,
        #[serde(default)]
        only_for_self: bool,
    },
    /// Adds or removes an emoji reaction on a message.
    ToggleReaction {
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
        #[serde(default)]
        is_big: bool,
    },
    /// Submits selected option indices on a poll message.
    VotePoll {
        chat_id: i64,
        message_id: i64,
        option_ids: Vec<i32>,
    },
    /// Invokes an inline keyboard callback button.
    ClickInlineButton {
        chat_id: i64,
        message_id: i64,
        payload_base64: String,
    },
    /// Searches known chats by title or username.
    SearchChats { query: String, limit: i32 },
    /// Searches messages within a chat or topic thread.
    SearchMessages {
        chat_id: i64,
        query: String,
        #[serde(default)]
        from_message_id: i64,
        #[serde(default)]
        offset: i32,
        limit: i32,
        #[serde(default)]
        message_thread_id: i64,
    },
    /// Downloads a TDLib media file (and automatically vaults + shreds Secret Chat plaintext files).
    DownloadMedia {
        chat_id: i64,
        file_id: i32,
        #[serde(default)]
        mime_type: Option<String>,
    },
    /// Cancels an in-flight TDLib media download.
    CancelMediaDownload { file_id: i32 },
    /// Sends a local photo, video, or document attachment to a chat or topic thread.
    SendMedia {
        chat_id: i64,
        kind: MediaSendKind,
        local_path: String,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        reply_to_message_id: Option<i64>,
        #[serde(default)]
        message_thread_id: i64,
    },

    // --- Dual-Plane Agent View (Plane B: Direct Hermes Gateway) ---
    /// Registers or updates a Hermes Agent endpoint in the fleet registry and encrypted index.
    RegisterAgent {
        endpoint: AgentEndpoint,
        #[serde(default)]
        session_token: Option<String>,
    },
    /// Disconnects and removes a Hermes Agent endpoint from the fleet and keystore.
    RemoveAgent { agent_id: String },
    /// Mints a gateway ticket and opens a direct `hermes-gateway-v1` WebSocket session.
    ConnectAgent {
        agent_id: String,
        #[serde(default)]
        session_token: Option<String>,
    },
    /// Gracefully closes the active WebSocket connection for `agent_id`.
    DisconnectAgent { agent_id: String },
    /// Sends a user message directly to a connected Hermes Agent over Plane B.
    SendAgentMessage {
        agent_id: String,
        #[serde(default)]
        session_id: Option<String>,
        text: String,
    },
    /// Responds to an interactive `srq-<n>` server prompt (approval, clarify, sudo, secret).
    RespondAgentPrompt {
        agent_id: String,
        request_id: String,
        result: Value,
    },
    /// Lists Hermes profiles via `profiles.list`.
    ListAgentProfiles { agent_id: String },
    /// Loads a cursor-paginated session transcript via `session.transcript`.
    LoadAgentTranscript {
        agent_id: String,
        session_id: String,
        #[serde(default)]
        cursor: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    /// Lists active and recent subagents via `subagent.list`.
    ListSubagents { agent_id: String },
    /// Tails live output for a subagent via `subagent.tail`.
    TailSubagent {
        agent_id: String,
        subagent_id: String,
    },
    /// Sends mid-run steering guidance to a subagent via `subagent.steer`.
    SteerSubagent {
        agent_id: String,
        subagent_id: String,
        message: String,
    },
    /// Interrupts a running subagent via `subagent.interrupt`.
    InterruptSubagent {
        agent_id: String,
        subagent_id: String,
    },

    // --- Snapshot ---
    /// Requests a full immutable `AppStateSnapshot`.
    GetSnapshot,
}

impl fmt::Debug for CoreCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SubmitAuthCode { .. } => f
                .debug_struct("SubmitAuthCode")
                .field("code", &"[REDACTED]")
                .finish(),
            Self::SubmitAuthPassword { .. } => f
                .debug_struct("SubmitAuthPassword")
                .field("password", &"[REDACTED]")
                .finish(),
            Self::SetPasscode { .. } => f
                .debug_struct("SetPasscode")
                .field("passcode", &"[REDACTED]")
                .finish(),
            Self::UnlockWithPasscode { .. } => f
                .debug_struct("UnlockWithPasscode")
                .field("passcode", &"[REDACTED]")
                .finish(),
            Self::RegisterAgent {
                endpoint,
                session_token,
            } => f
                .debug_struct("RegisterAgent")
                .field("endpoint", endpoint)
                .field(
                    "session_token",
                    &session_token.as_ref().map(|_| "[REDACTED]"),
                )
                .finish(),
            Self::ConnectAgent {
                agent_id,
                session_token,
            } => f
                .debug_struct("ConnectAgent")
                .field("agent_id", agent_id)
                .field(
                    "session_token",
                    &session_token.as_ref().map(|_| "[REDACTED]"),
                )
                .finish(),
            Self::RespondAgentPrompt {
                agent_id,
                request_id,
                ..
            } => f
                .debug_struct("RespondAgentPrompt")
                .field("agent_id", agent_id)
                .field("request_id", request_id)
                .field("result", &"[REDACTED]")
                .finish(),
            Self::AddProxy { proxy } => f.debug_struct("AddProxy").field("proxy", proxy).finish(),
            other => {
                let tag = serde_json::to_value(other)
                    .ok()
                    .and_then(|v| v.get("command").and_then(Value::as_str).map(str::to_string))
                    .unwrap_or_else(|| "CoreCommand".to_string());
                f.debug_struct("CoreCommand").field("command", &tag).finish()
            }
        }
    }
}
