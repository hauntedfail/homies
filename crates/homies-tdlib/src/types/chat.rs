//! Core chat, chat list, folder, file, and connection state types.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use super::forum::{
    ForumTopicInfo, SecretChat, SecretChatState, SponsoredMessage, UserTypeBot,
};
use super::{json_bool, json_i32, json_i64, json_string};

/// Telegram chat category returned in TDLib `chat.type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatType {
    /// One-on-one cloud direct message with a user or bot.
    Private {
        /// Peer user identifier.
        user_id: i64,
    },
    /// Legacy basic group chat.
    BasicGroup {
        /// Basic group identifier.
        basic_group_id: i64,
    },
    /// Supergroup, broadcast channel, or forum supergroup.
    Supergroup {
        /// Supergroup identifier.
        supergroup_id: i64,
        /// True when this supergroup is a broadcast channel.
        is_channel: bool,
        /// True when forum topics are enabled on this supergroup.
        #[serde(default)]
        is_forum: bool,
    },
    /// End-to-End Encrypted Secret Chat bound to this single device.
    Secret {
        /// Secret chat identifier used by `getSecretChat` / `closeSecretChat`.
        secret_chat_id: i32,
        /// Remote peer user identifier.
        user_id: i64,
    },
}

impl ChatType {
    /// Parses a TDLib `chatType*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value.get("@type").and_then(Value::as_str)? {
            "chatTypePrivate" => Some(Self::Private {
                user_id: json_i64(value.get("user_id")).unwrap_or(0),
            }),
            "chatTypeBasicGroup" => Some(Self::BasicGroup {
                basic_group_id: json_i64(value.get("basic_group_id")).unwrap_or(0),
            }),
            "chatTypeSupergroup" => Some(Self::Supergroup {
                supergroup_id: json_i64(value.get("supergroup_id")).unwrap_or(0),
                is_channel: json_bool(value.get("is_channel")),
                is_forum: json_bool(value.get("is_forum")),
            }),
            "chatTypeSecret" => Some(Self::Secret {
                secret_chat_id: json_i32(value.get("secret_chat_id")).unwrap_or(0),
                user_id: json_i64(value.get("user_id")).unwrap_or(0),
            }),
            _ => None,
        }
    }
}

/// Chat list container identifier (`chatListMain`, `chatListArchive`, `chatListFolder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatList {
    /// Primary chat list.
    Main,
    /// Archived chats list.
    Archive,
    /// Custom user folder by folder identifier.
    Folder {
        /// Numeric TDLib chat folder identifier.
        #[serde(alias = "chat_folder_id")]
        folder_id: i32,
    },
}

impl ChatList {
    /// Parses a TDLib `chatList*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value.get("@type").and_then(Value::as_str)? {
            "chatListMain" => Some(Self::Main),
            "chatListArchive" => Some(Self::Archive),
            "chatListFolder" => Some(Self::Folder {
                folder_id: json_i32(value.get("chat_folder_id")).unwrap_or(0),
            }),
            _ => None,
        }
    }

    /// Serializes this chat list into a TDLib `chatList*` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        match self {
            Self::Main => json!({ "@type": "chatListMain" }),
            Self::Archive => json!({ "@type": "chatListArchive" }),
            Self::Folder { folder_id } => json!({
                "@type": "chatListFolder",
                "chat_folder_id": folder_id,
            }),
        }
    }
}

/// Summary metadata for a custom chat folder (`chatFolderInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatFolderInfo {
    /// Unique folder identifier.
    pub id: i32,
    /// Folder display title.
    pub name: String,
    /// Optional TDLib icon name.
    pub icon_name: Option<String>,
    /// Folder accent color identifier.
    pub color_id: i32,
}

impl ChatFolderInfo {
    /// Parses a TDLib `chatFolderInfo` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let id = json_i32(value.get("id"))?;
        let name = value
            .get("name")
            .and_then(|v| {
                v.as_str().map(str::to_string).or_else(|| {
                    v.get("text")
                        .and_then(|t| t.get("text"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
            })
            .or_else(|| {
                value
                    .get("title")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        let icon_name = value
            .get("icon")
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(Self {
            id,
            name,
            icon_name,
            color_id: json_i32(value.get("color_id")).unwrap_or(-1),
        })
    }
}

/// Ordering position of a chat within a [`ChatList`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatPosition {
    /// Target chat list.
    pub list: ChatList,
    /// TDLib descending sort order key (`0` means removed from list).
    pub order: i64,
    /// Whether the chat is pinned in this list.
    pub is_pinned: bool,
}

impl ChatPosition {
    /// Parses a TDLib `chatPosition` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let list = value.get("list").and_then(ChatList::from_json)?;
        Some(Self {
            list,
            order: json_i64(value.get("order")).unwrap_or(0),
            is_pinned: json_bool(value.get("is_pinned")),
        })
    }
}

/// Per-chat notification mute preferences for `setChatNotificationSettings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatNotificationSettings {
    /// Mute duration in seconds (`0` for unmuted, `i32::MAX` for indefinitely muted).
    pub mute_for: i32,
    /// Whether to inherit the global scope mute default instead of `mute_for`.
    pub use_default_mute_for: bool,
}

impl ChatNotificationSettings {
    /// Serializes into a TDLib `chatNotificationSettings` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        json!({
            "@type": "chatNotificationSettings",
            "use_default_mute_for": self.use_default_mute_for,
            "mute_for": self.mute_for,
            "use_default_sound": true,
            "sound_id": "0",
            "use_default_show_preview": true,
            "show_preview": true,
            "use_default_mute_stories": true,
            "mute_stories": false,
            "use_default_story_sound": true,
            "story_sound_id": "0",
            "use_default_show_story_sender": true,
            "show_story_sender": true,
            "use_default_disable_pinned_message_notifications": true,
            "disable_pinned_message_notifications": false,
            "use_default_disable_mention_notifications": true,
            "disable_mention_notifications": false,
        })
    }
}

/// Core Telegram chat metadata (`chat`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    /// Unique chat identifier.
    pub id: i64,
    /// Chat kind and peer linkage.
    pub chat_type: ChatType,
    /// Display title of the chat.
    pub title: String,
    /// Number of unread messages in this chat.
    pub unread_count: i32,
    /// Identifier of the last read incoming message.
    pub last_read_inbox_message_id: i64,
    /// Identifier of the last read outgoing message.
    pub last_read_outbox_message_id: i64,
    /// Active auto-delete / self-destruct TTL in seconds (`0` when disabled).
    pub message_auto_delete_time: i32,
    /// Whether this chat is pinned in its primary list.
    pub is_pinned: bool,
    /// Current notification mute duration in seconds.
    pub mute_for: i32,
    /// Positions across chat lists and folders.
    #[serde(default)]
    pub positions: Vec<ChatPosition>,
    /// True when the chat should be displayed as a topic list (forums / bot threads).
    #[serde(default)]
    pub view_as_topics: bool,
}

impl Chat {
    /// Parses a TDLib `chat` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let id = json_i64(value.get("id"))?;
        let chat_type = value
            .get("type")
            .and_then(ChatType::from_json)
            .unwrap_or(ChatType::Private { user_id: 0 });
        let positions: Vec<ChatPosition> = value
            .get("positions")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(ChatPosition::from_json).collect())
            .unwrap_or_default();
        let is_pinned = positions.iter().any(|p| p.is_pinned) || json_bool(value.get("is_pinned"));
        let mute_for = value
            .get("notification_settings")
            .and_then(|s| json_i32(s.get("mute_for")))
            .unwrap_or(0);
        Some(Self {
            id,
            chat_type,
            title: json_string(value.get("title")),
            unread_count: json_i32(value.get("unread_count")).unwrap_or(0),
            last_read_inbox_message_id: json_i64(value.get("last_read_inbox_message_id"))
                .unwrap_or(0),
            last_read_outbox_message_id: json_i64(value.get("last_read_outbox_message_id"))
                .unwrap_or(0),
            message_auto_delete_time: json_i32(value.get("message_auto_delete_time")).unwrap_or(0),
            is_pinned,
            mute_for,
            positions,
            view_as_topics: json_bool(value.get("view_as_topics")),
        })
    }
}

/// TDLib network connection state reported via `updateConnectionState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    /// Waiting for OS network availability or blocked by kill-switch.
    WaitingForNetwork,
    /// Establishing connection to a configured proxy.
    ConnectingToProxy,
    /// Establishing connection to Telegram data centers.
    Connecting,
    /// Catching up on missed updates.
    Updating,
    /// Connected and up to date.
    Ready,
}

impl ConnectionState {
    /// Parses a TDLib `connectionState*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value.get("@type").and_then(Value::as_str)? {
            "connectionStateWaitingForNetwork" => Some(Self::WaitingForNetwork),
            "connectionStateConnectingToProxy" => Some(Self::ConnectingToProxy),
            "connectionStateConnecting" => Some(Self::Connecting),
            "connectionStateUpdating" => Some(Self::Updating),
            "connectionStateReady" => Some(Self::Ready),
            _ => None,
        }
    }
}

/// Local download state for a TDLib `file` object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileInfo {
    /// Unique TDLib file identifier.
    pub id: i32,
    /// Exact file size in bytes when known.
    pub size: i64,
    /// Approximate expected file size in bytes.
    pub expected_size: i64,
    /// Path to the local temporary file if present.
    pub local_path: Option<String>,
    /// True while TDLib is actively downloading this file.
    pub is_downloading_active: bool,
    /// True once the entire file is present locally.
    pub is_downloading_completed: bool,
    /// Number of bytes downloaded so far.
    pub downloaded_size: i64,
}

impl FileInfo {
    /// Parses a TDLib `file` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let id = json_i32(value.get("id"))?;
        let local = value.get("local");
        let local_path = local
            .and_then(|l| l.get("path"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(Self {
            id,
            size: json_i64(value.get("size")).unwrap_or(0),
            expected_size: json_i64(value.get("expected_size")).unwrap_or(0),
            local_path,
            is_downloading_active: local
                .map(|l| json_bool(l.get("is_downloading_active")))
                .unwrap_or(false),
            is_downloading_completed: local
                .map(|l| json_bool(l.get("is_downloading_completed")))
                .unwrap_or(false),
            downloaded_size: local
                .and_then(|l| json_i64(l.get("downloaded_size")))
                .unwrap_or(0),
        })
    }
}
