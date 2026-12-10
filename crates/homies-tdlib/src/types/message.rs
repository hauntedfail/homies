//! Message payload, reaction, poll, draft, and live pending draft types.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use super::content::MessageContent;
pub use super::entities::{
    FormattedText, InlineKeyboardButton, ReplyMarkup, RichMessageBlock, TextEntity, TextEntityType,
};
use super::{json_bool, json_i32, json_i64, json_string};

/// Individual choice inside a Telegram poll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollOption {
    /// Option display text.
    pub text: String,
    /// Number of voters who selected this option.
    pub voter_count: i32,
    /// Percentage of total votes (`0..=100`).
    pub vote_percentage: i32,
    /// True if the current user selected this option.
    pub is_chosen: bool,
}

impl PollOption {
    /// Parses a TDLib `pollOption` JSON object.
    pub fn from_json(value: &Value) -> Self {
        let text = value
            .get("text")
            .and_then(|t| {
                t.as_str()
                    .map(str::to_string)
                    .or_else(|| t.get("text").and_then(Value::as_str).map(str::to_string))
            })
            .unwrap_or_default();
        Self {
            text,
            voter_count: json_i32(value.get("voter_count")).unwrap_or(0),
            vote_percentage: json_i32(value.get("vote_percentage")).unwrap_or(0),
            is_chosen: json_bool(value.get("is_chosen")),
        }
    }
}

/// Poll metadata carried by [`MessageContent::Poll`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PollData {
    /// Unique 64-bit poll identifier.
    pub id: i64,
    /// Poll question text.
    pub question: String,
    /// Available answer options.
    pub options: Vec<PollOption>,
    /// Total number of voters.
    pub total_voter_count: i32,
    /// True if voter identities are hidden.
    pub is_anonymous: bool,
    /// True if the poll has been closed.
    pub is_closed: bool,
    /// True if multiple selections are permitted.
    pub allow_multiple_answers: bool,
    /// True if this poll is a quiz with a single correct option.
    pub is_quiz: bool,
}

impl PollData {
    /// Parses a TDLib `poll` JSON object.
    pub fn from_json(value: &Value) -> Self {
        let question = value
            .get("question")
            .and_then(|q| {
                q.as_str()
                    .map(str::to_string)
                    .or_else(|| q.get("text").and_then(Value::as_str).map(str::to_string))
            })
            .unwrap_or_default();
        let options = value
            .get("options")
            .and_then(Value::as_array)
            .map(|items| items.iter().map(PollOption::from_json).collect())
            .unwrap_or_default();
        let poll_type = value.get("type");
        let is_quiz = poll_type
            .and_then(|t| t.get("@type"))
            .and_then(Value::as_str)
            == Some("pollTypeQuiz");
        let allow_multiple_answers = poll_type
            .map(|t| json_bool(t.get("allow_multiple_answers")))
            .unwrap_or(false);
        Self {
            id: json_i64(value.get("id")).unwrap_or(0),
            question,
            options,
            total_voter_count: json_i32(value.get("total_voter_count")).unwrap_or(0),
            is_anonymous: json_bool(value.get("is_anonymous")),
            is_closed: json_bool(value.get("is_closed")),
            allow_multiple_answers,
            is_quiz,
        }
    }
}

/// Reaction count entry on a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageReaction {
    /// Unicode emoji or custom emoji identifier string.
    pub emoji: String,
    /// Total number of users who reacted with this emoji.
    pub total_count: i32,
    /// True if the current user selected this reaction.
    pub is_chosen: bool,
}

impl MessageReaction {
    /// Parses a TDLib `messageReaction` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let reaction_type = value.get("type")?;
        let emoji = match reaction_type.get("@type").and_then(Value::as_str) {
            Some("reactionTypeEmoji") => json_string(reaction_type.get("emoji")),
            Some("reactionTypeCustomEmoji") => {
                format!(
                    "custom:{}",
                    json_i64(reaction_type.get("custom_emoji_id")).unwrap_or(0)
                )
            }
            _ => return None,
        };
        Some(Self {
            emoji,
            total_count: json_i32(value.get("total_count")).unwrap_or(0),
            is_chosen: json_bool(value.get("is_chosen")),
        })
    }
}

/// Sender identity on a message (`messageSenderUser` or `messageSenderChat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessageSender {
    /// Message authored by a user account or bot.
    User {
        /// Author user identifier.
        user_id: i64,
    },
    /// Message authored on behalf of a channel or group chat.
    Chat {
        /// Author chat identifier.
        chat_id: i64,
    },
}

impl MessageSender {
    /// Parses a TDLib `messageSender*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value.get("@type").and_then(Value::as_str)? {
            "messageSenderUser" => Some(Self::User {
                user_id: json_i64(value.get("user_id")).unwrap_or(0),
            }),
            "messageSenderChat" => Some(Self::Chat {
                chat_id: json_i64(value.get("chat_id")).unwrap_or(0),
            }),
            _ => None,
        }
    }
}

/// Live streaming text draft emitted by TDLib 1.8.71 `updatePendingTextMessage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTextMessage {
    /// Chat receiving the live streaming draft.
    pub chat_id: i64,
    /// Forum or Bot Threaded Mode topic identifier (`0` when unthreaded).
    pub forum_topic_id: i64,
    /// Unique draft stream identifier for flicker-free in-place updates.
    pub draft_id: i64,
    /// Current formatted text snapshot of the streaming draft.
    pub text: FormattedText,
}

impl PendingTextMessage {
    /// Parses a TDLib `updatePendingTextMessage` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let chat_id = json_i64(value.get("chat_id"))?;
        let forum_topic_id = json_i64(value.get("forum_topic_id")).unwrap_or(0);
        let draft_id = json_i64(value.get("draft_id")).unwrap_or(0);
        let text = value
            .get("text")
            .map(FormattedText::from_json)
            .unwrap_or_default();
        Some(Self {
            chat_id,
            forum_topic_id,
            draft_id,
            text,
        })
    }
}

/// Core Telegram message record (`message`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Unique message identifier within `chat_id`.
    pub id: i64,
    /// Owning chat identifier.
    pub chat_id: i64,
    /// Forum or comment thread identifier (`0` if not in a thread).
    pub message_thread_id: i64,
    /// Sender identity when known.
    pub sender: Option<MessageSender>,
    /// True if sent by the current account.
    pub is_outgoing: bool,
    /// Unix timestamp (seconds) when the message was sent.
    pub date: i32,
    /// Unix timestamp (seconds) of the last edit (`0` if never edited).
    pub edit_date: i32,
    /// Optional replied-to message identifier.
    pub reply_to_message_id: Option<i64>,
    /// Typed message content payload.
    pub content: MessageContent,
    /// Optional inline keyboard or reply markup.
    pub reply_markup: Option<ReplyMarkup>,
    /// Aggregated reaction counts on this message.
    #[serde(default)]
    pub reactions: Vec<MessageReaction>,
}

impl Message {
    /// Parses a TDLib `message` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let id = json_i64(value.get("id"))?;
        let chat_id = json_i64(value.get("chat_id")).unwrap_or(0);
        let reply_to_message_id = value
            .get("reply_to")
            .and_then(|r| json_i64(r.get("message_id")))
            .or_else(|| json_i64(value.get("reply_to_message_id")))
            .filter(|&mid| mid != 0);
        let reactions = value
            .get("interaction_info")
            .and_then(|ii| ii.get("reactions"))
            .and_then(|r| r.get("reactions").or(Some(r)))
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(MessageReaction::from_json)
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            id,
            chat_id,
            message_thread_id: json_i64(value.get("message_thread_id")).unwrap_or(0),
            sender: value.get("sender_id").and_then(MessageSender::from_json),
            is_outgoing: json_bool(value.get("is_outgoing")),
            date: json_i32(value.get("date")).unwrap_or(0),
            edit_date: json_i32(value.get("edit_date")).unwrap_or(0),
            reply_to_message_id,
            content: value
                .get("content")
                .map(MessageContent::from_json)
                .unwrap_or(MessageContent::Unsupported),
            reply_markup: value.get("reply_markup").and_then(ReplyMarkup::from_json),
            reactions,
        })
    }
}

/// Synchronized composer draft attached to a chat or topic (`draftMessage`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftMessage {
    /// Optional replied-to message identifier.
    pub reply_to_message_id: Option<i64>,
    /// Unix timestamp when the draft was last edited.
    pub date: i32,
    /// Draft text content.
    pub text: FormattedText,
}

impl DraftMessage {
    /// Parses a TDLib `draftMessage` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = value
            .get("input_message_text")
            .and_then(|input| input.get("text"))
            .map(FormattedText::from_json)
            .or_else(|| value.get("text").map(FormattedText::from_json))?;
        let reply_to_message_id = value
            .get("reply_to")
            .and_then(|r| json_i64(r.get("message_id")))
            .or_else(|| json_i64(value.get("reply_to_message_id")))
            .filter(|&id| id != 0);
        Some(Self {
            reply_to_message_id,
            date: json_i32(value.get("date")).unwrap_or(0),
            text,
        })
    }

    /// Serializes this draft into a TDLib `draftMessage` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        let reply_to = self.reply_to_message_id.map(|message_id| {
            json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": message_id,
            })
        });
        json!({
            "@type": "draftMessage",
            "reply_to": reply_to,
            "date": self.date,
            "input_message_text": {
                "@type": "inputMessageText",
                "text": self.text.to_tdlib_json(),
            },
        })
    }
}
