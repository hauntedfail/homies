//! Secret Chat, Forum Topic, Bot Threaded Mode, and Channel Sponsored Message types.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::content::MessageContent;
use super::{json_bool, json_i32, json_i64, json_string};

/// Lifecycle state of an End-to-End Encrypted Secret Chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretChatState {
    /// Key exchange handshake has not completed yet.
    Pending,
    /// Shared secret is established and encrypted messages may be exchanged.
    Ready,
    /// Secret chat has been permanently closed.
    Closed,
}

impl SecretChatState {
    /// Parses a TDLib `secretChatState*` JSON object.
    pub fn from_json(value: &Value) -> Self {
        match value.get("@type").and_then(Value::as_str) {
            Some("secretChatStateReady") => Self::Ready,
            Some("secretChatStateClosed") => Self::Closed,
            _ => Self::Pending,
        }
    }
}

/// Metadata for an End-to-End Encrypted Secret Chat (`secretChat`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretChat {
    /// Secret chat identifier.
    pub id: i32,
    /// Peer user identifier.
    pub user_id: i64,
    /// Current handshake/lifecycle state.
    pub state: SecretChatState,
    /// True if the local user initiated this secret chat.
    pub is_outbound: bool,
    /// Base64-encoded SHA-1/SHA-256 key fingerprint hash for visual verification.
    pub key_hash: String,
    /// Negotiated Secret Chat protocol layer version.
    pub layer: i32,
}

impl SecretChat {
    /// Parses a TDLib `secretChat` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let id = json_i32(value.get("id"))?;
        let state = value
            .get("state")
            .map(SecretChatState::from_json)
            .unwrap_or(SecretChatState::Pending);
        Some(Self {
            id,
            user_id: json_i64(value.get("user_id")).unwrap_or(0),
            state,
            is_outbound: json_bool(value.get("is_outbound")),
            key_hash: json_string(value.get("key_hash")),
            layer: json_i32(value.get("layer")).unwrap_or(0),
        })
    }
}

/// Bot Threaded Mode capabilities exposed on TDLib 1.8.71 `userTypeBot`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserTypeBot {
    /// True when the bot supports threaded forum-like topics in private chat.
    #[serde(default)]
    pub has_topics: bool,
    /// True when end users may create new topics inside the private bot chat.
    #[serde(default)]
    pub allows_users_to_create_topics: bool,
    /// True when the client should show a topic navigation sidebar for this bot.
    #[serde(default)]
    pub has_topic_sidebar: bool,
}

impl UserTypeBot {
    /// Parses a TDLib `userTypeBot` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        if value.get("@type").and_then(Value::as_str) != Some("userTypeBot") {
            return None;
        }
        Some(Self {
            has_topics: json_bool(value.get("has_topics")),
            allows_users_to_create_topics: json_bool(value.get("allows_users_to_create_topics")),
            has_topic_sidebar: json_bool(value.get("has_topic_sidebar")),
        })
    }
}

/// Forum or Bot Threaded Mode topic metadata (`forumTopicInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForumTopicInfo {
    /// Thread identifier for sending and querying messages in this topic.
    pub message_thread_id: i64,
    /// Topic display name.
    pub name: String,
    /// Optional custom emoji identifier for the topic icon.
    pub icon_custom_emoji_id: Option<i64>,
    /// True for the non-deletable General topic (`id = 1`).
    pub is_general: bool,
    /// True when the topic is closed to non-admin replies.
    pub is_closed: bool,
    /// True when the topic is pinned to the top of the topic list.
    pub is_pinned: bool,
    /// True when the General topic is hidden from the topic list.
    pub is_hidden: bool,
    /// True when this topic has been deleted.
    pub is_deleted: bool,
}

impl ForumTopicInfo {
    /// Parses a TDLib `forumTopicInfo` or wrapper `forumTopic` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let info = value.get("info").unwrap_or(value);
        let message_thread_id = json_i64(info.get("message_thread_id"))
            .or_else(|| json_i64(info.get("forum_topic_id")))?;
        let icon_custom_emoji_id = info
            .get("icon")
            .and_then(|icon| json_i64(icon.get("custom_emoji_id")))
            .or_else(|| json_i64(info.get("icon_custom_emoji_id")))
            .filter(|&id| id != 0);
        Some(Self {
            message_thread_id,
            name: json_string(info.get("name")),
            icon_custom_emoji_id,
            is_general: json_bool(info.get("is_general")),
            is_closed: json_bool(info.get("is_closed")),
            is_pinned: json_bool(info.get("is_pinned")) || json_bool(value.get("is_pinned")),
            is_hidden: json_bool(info.get("is_hidden")),
            is_deleted: json_bool(info.get("is_deleted")),
        })
    }
}

/// Official Telegram Channel Sponsored Message (`sponsoredMessage`), displayed unmodified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SponsoredMessage {
    /// Sponsored message identifier used for impression and click reporting.
    pub message_id: i64,
    /// True when the message is a recommendation rather than a paid ad.
    pub is_recommended: bool,
    /// True when users can submit a report for this sponsored message.
    pub can_be_reported: bool,
    /// Rich content body of the sponsored message.
    pub content: MessageContent,
    /// Sponsor display title.
    pub sponsor_title: String,
    /// Optional sponsor destination URL.
    pub sponsor_url: Option<String>,
    /// Optional additional disclosure text supplied by Telegram.
    pub additional_info: Option<String>,
}

impl SponsoredMessage {
    /// Parses a TDLib `sponsoredMessage` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let message_id = json_i64(value.get("message_id"))?;
        let content = value
            .get("content")
            .map(MessageContent::from_json)
            .unwrap_or(MessageContent::Unsupported);
        let sponsor_title = value
            .get("title")
            .or_else(|| value.get("sponsor_title"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let sponsor_url = value
            .get("sponsor")
            .and_then(|s| s.get("url"))
            .or_else(|| value.get("sponsor_url"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let additional_info = value
            .get("additional_info")
            .or_else(|| value.get("sponsor").and_then(|s| s.get("info")))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(Self {
            message_id,
            is_recommended: json_bool(value.get("is_recommended")),
            can_be_reported: json_bool(value.get("can_be_reported")),
            content,
            sponsor_title,
            sponsor_url,
            additional_info,
        })
    }
}
