//! Typed TDLib update events parsed from asynchronous JSON frames.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::auth::AuthorizationState;
use super::chat::{
    Chat, ChatFolderInfo, ChatPosition, ConnectionState, FileInfo, ForumTopicInfo, SecretChat,
};
use super::entities::ReplyMarkup;
use super::message::{DraftMessage, Message, MessageContent, PendingTextMessage};
use super::{json_bool, json_i32, json_i64};

/// Strongly typed representation of incoming asynchronous TDLib `update*` events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TdUpdate {
    /// Authorization state transition (`updateAuthorizationState`).
    AuthorizationState(AuthorizationState),
    /// Newly discovered or loaded chat (`updateNewChat`).
    NewChat(Chat),
    /// Last message changed in a chat (`updateChatLastMessage`).
    ChatLastMessage {
        /// Chat identifier.
        chat_id: i64,
        /// New last message, if any.
        last_message: Option<Message>,
        /// Updated positions across chat lists.
        positions: Vec<ChatPosition>,
    },
    /// Chat ordering position changed (`updateChatPosition`).
    ChatPosition {
        /// Chat identifier.
        chat_id: i64,
        /// Updated chat position.
        position: ChatPosition,
    },
    /// Incoming messages were read (`updateChatReadInbox`).
    ChatReadInbox {
        /// Chat identifier.
        chat_id: i64,
        /// Identifier of the newest read incoming message.
        last_read_inbox_message_id: i64,
        /// Updated unread message count.
        unread_count: i32,
    },
    /// Outgoing messages were read by the peer (`updateChatReadOutbox`).
    ChatReadOutbox {
        /// Chat identifier.
        chat_id: i64,
        /// Identifier of the newest read outgoing message.
        last_read_outbox_message_id: i64,
    },
    /// Cloud-synced composer draft updated (`updateChatDraftMessage`).
    ChatDraftMessage {
        /// Chat identifier.
        chat_id: i64,
        /// Updated draft, or `None` when cleared.
        draft_message: Option<DraftMessage>,
        /// Updated positions across chat lists.
        positions: Vec<ChatPosition>,
    },
    /// New message arrived in a chat (`updateNewMessage`).
    NewMessage(Message),
    /// Existing message content changed (`updateMessageContent`).
    MessageContent {
        /// Chat identifier.
        chat_id: i64,
        /// Message identifier.
        message_id: i64,
        /// Replacement content payload.
        new_content: MessageContent,
    },
    /// Existing message was edited (`updateMessageEdited`).
    MessageEdited {
        /// Chat identifier.
        chat_id: i64,
        /// Message identifier.
        message_id: i64,
        /// Unix timestamp of the edit.
        edit_date: i32,
        /// Optional updated reply markup.
        reply_markup: Option<ReplyMarkup>,
    },
    /// Messages deleted from a chat (`updateDeleteMessages`).
    DeleteMessages {
        /// Chat identifier.
        chat_id: i64,
        /// Identifiers of deleted messages.
        message_ids: Vec<i64>,
        /// True if permanently deleted on the server.
        is_permanent: bool,
        /// True if evicted only from local cache.
        from_cache: bool,
    },
    /// Secret Chat metadata or handshake state changed (`updateSecretChat`).
    SecretChat(SecretChat),
    /// Forum or Bot Threaded Mode topic info changed (`updateForumTopicInfo`).
    ForumTopicInfo {
        /// Owning chat identifier (`0` when omitted by TDLib).
        chat_id: i64,
        /// Updated topic metadata.
        info: ForumTopicInfo,
    },
    /// Live streaming bot draft snapshot (`updatePendingTextMessage`).
    PendingTextMessage(PendingTextMessage),
    /// Local file download/upload progress updated (`updateFile`).
    File(FileInfo),
    /// Custom chat folder list updated (`updateChatFolders`).
    ChatFolders {
        /// Ordered folder summaries.
        chat_folders: Vec<ChatFolderInfo>,
        /// Index of the main chat list among folders.
        main_chat_list_position: i32,
    },
    /// TDLib connection state changed (`updateConnectionState`).
    ConnectionState {
        /// Updated TDLib network connection state.
        state: ConnectionState,
    },
    /// Unhandled or future TDLib JSON update preserved verbatim.
    Unknown(Value),
}

impl TdUpdate {
    /// Parses an arbitrary TDLib JSON frame into a typed [`TdUpdate`].
    ///
    /// Unrecognized or malformed updates gracefully fall back to [`TdUpdate::Unknown`].
    pub fn from_json(value: Value) -> Self {
        let Some(kind) = value.get("@type").and_then(Value::as_str) else {
            return Self::Unknown(value);
        };

        match kind {
            "updateAuthorizationState" => value
                .get("authorization_state")
                .and_then(AuthorizationState::from_json)
                .map(Self::AuthorizationState)
                .unwrap_or(Self::Unknown(value)),

            "updateNewChat" => value
                .get("chat")
                .and_then(Chat::from_json)
                .map(Self::NewChat)
                .unwrap_or(Self::Unknown(value)),

            "updateChatLastMessage" => match json_i64(value.get("chat_id")) {
                Some(chat_id) => Self::ChatLastMessage {
                    chat_id,
                    last_message: value.get("last_message").and_then(Message::from_json),
                    positions: parse_positions(value.get("positions")),
                },
                None => Self::Unknown(value),
            },

            "updateChatPosition" => {
                match (
                    json_i64(value.get("chat_id")),
                    value.get("position").and_then(ChatPosition::from_json),
                ) {
                    (Some(chat_id), Some(position)) => Self::ChatPosition { chat_id, position },
                    _ => Self::Unknown(value),
                }
            }

            "updateChatReadInbox" => match json_i64(value.get("chat_id")) {
                Some(chat_id) => Self::ChatReadInbox {
                    chat_id,
                    last_read_inbox_message_id: json_i64(value.get("last_read_inbox_message_id"))
                        .unwrap_or(0),
                    unread_count: json_i32(value.get("unread_count")).unwrap_or(0),
                },
                None => Self::Unknown(value),
            },

            "updateChatReadOutbox" => match json_i64(value.get("chat_id")) {
                Some(chat_id) => Self::ChatReadOutbox {
                    chat_id,
                    last_read_outbox_message_id: json_i64(value.get("last_read_outbox_message_id"))
                        .unwrap_or(0),
                },
                None => Self::Unknown(value),
            },

            "updateChatDraftMessage" => match json_i64(value.get("chat_id")) {
                Some(chat_id) => Self::ChatDraftMessage {
                    chat_id,
                    draft_message: value.get("draft_message").and_then(DraftMessage::from_json),
                    positions: parse_positions(value.get("positions")),
                },
                None => Self::Unknown(value),
            },

            "updateNewMessage" => value
                .get("message")
                .and_then(Message::from_json)
                .map(Self::NewMessage)
                .unwrap_or(Self::Unknown(value)),

            "updateMessageContent" => {
                match (
                    json_i64(value.get("chat_id")),
                    json_i64(value.get("message_id")),
                ) {
                    (Some(chat_id), Some(message_id)) => Self::MessageContent {
                        chat_id,
                        message_id,
                        new_content: value
                            .get("new_content")
                            .map(MessageContent::from_json)
                            .unwrap_or(MessageContent::Unsupported),
                    },
                    _ => Self::Unknown(value),
                }
            }

            "updateMessageEdited" => {
                match (
                    json_i64(value.get("chat_id")),
                    json_i64(value.get("message_id")),
                ) {
                    (Some(chat_id), Some(message_id)) => Self::MessageEdited {
                        chat_id,
                        message_id,
                        edit_date: json_i32(value.get("edit_date")).unwrap_or(0),
                        reply_markup: value.get("reply_markup").and_then(ReplyMarkup::from_json),
                    },
                    _ => Self::Unknown(value),
                }
            }

            "updateDeleteMessages" => match json_i64(value.get("chat_id")) {
                Some(chat_id) => {
                    let message_ids = value
                        .get("message_ids")
                        .and_then(Value::as_array)
                        .map(|arr| arr.iter().filter_map(|v| json_i64(Some(v))).collect())
                        .unwrap_or_default();
                    Self::DeleteMessages {
                        chat_id,
                        message_ids,
                        is_permanent: json_bool(value.get("is_permanent")),
                        from_cache: json_bool(value.get("from_cache")),
                    }
                }
                None => Self::Unknown(value),
            },

            "updateSecretChat" => value
                .get("secret_chat")
                .and_then(SecretChat::from_json)
                .map(Self::SecretChat)
                .unwrap_or(Self::Unknown(value)),

            "updateForumTopicInfo" => {
                let info_node = value.get("info").unwrap_or(&value);
                match ForumTopicInfo::from_json(info_node) {
                    Some(info) => {
                        let chat_id = json_i64(value.get("chat_id"))
                            .or_else(|| json_i64(info_node.get("chat_id")))
                            .unwrap_or(0);
                        Self::ForumTopicInfo { chat_id, info }
                    }
                    None => Self::Unknown(value),
                }
            }

            "updatePendingTextMessage" => PendingTextMessage::from_json(&value)
                .map(Self::PendingTextMessage)
                .unwrap_or(Self::Unknown(value)),

            "updateFile" => value
                .get("file")
                .and_then(FileInfo::from_json)
                .map(Self::File)
                .unwrap_or(Self::Unknown(value)),

            "updateChatFolders" => {
                let chat_folders = value
                    .get("chat_folders")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().filter_map(ChatFolderInfo::from_json).collect())
                    .unwrap_or_default();
                Self::ChatFolders {
                    chat_folders,
                    main_chat_list_position: json_i32(value.get("main_chat_list_position"))
                        .unwrap_or(0),
                }
            }

            "updateConnectionState" => value
                .get("state")
                .and_then(ConnectionState::from_json)
                .map(|state| Self::ConnectionState { state })
                .unwrap_or(Self::Unknown(value)),

            _ => Self::Unknown(value),
        }
    }
}

fn parse_positions(value: Option<&Value>) -> Vec<ChatPosition> {
    value
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(ChatPosition::from_json).collect())
        .unwrap_or_default()
}
