//! Formatted text entities, inline keyboards, and rich message block types.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::json_i64;

/// Supported Telegram text entity styles and metadata tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TextEntityType {
    /// Bold text span.
    Bold,
    /// Italic text span.
    Italic,
    /// Underlined text span.
    Underline,
    /// Strikethrough text span.
    Strikethrough,
    /// Hidden spoiler text span.
    Spoiler,
    /// Inline monospace code span.
    Code,
    /// Multi-line preformatted block with optional language hint.
    Pre {
        /// Optional language identifier.
        #[serde(default)]
        language: String,
    },
    /// Syntax-highlighted fenced code block.
    PreCode {
        /// Programming language identifier.
        #[serde(default)]
        language: String,
    },
    /// Standard blockquote span.
    BlockQuote,
    /// Collapsible expandable blockquote span.
    ExpandableBlockQuote,
    /// Hyperlink attached to text.
    TextUrl {
        /// Target URL.
        url: String,
    },
    /// Username mention (`@username`).
    Mention,
    /// Hashtag (`#tag`).
    Hashtag,
    /// Bot slash command (`/command`).
    BotCommand,
    /// Custom animated or static emoji reference.
    CustomEmoji {
        /// Unique 64-bit custom emoji document identifier.
        custom_emoji_id: i64,
    },
}

impl TextEntityType {
    /// Parses a TDLib `textEntityType*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let kind = value.get("@type").and_then(Value::as_str)?;
        match kind {
            "textEntityTypeBold" => Some(Self::Bold),
            "textEntityTypeItalic" => Some(Self::Italic),
            "textEntityTypeUnderline" => Some(Self::Underline),
            "textEntityTypeStrikethrough" => Some(Self::Strikethrough),
            "textEntityTypeSpoiler" => Some(Self::Spoiler),
            "textEntityTypeCode" => Some(Self::Code),
            "textEntityTypePre" => Some(Self::Pre {
                language: value
                    .get("language")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "textEntityTypePreCode" => Some(Self::PreCode {
                language: value
                    .get("language")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "textEntityTypeBlockQuote" => Some(Self::BlockQuote),
            "textEntityTypeExpandableBlockQuote" => Some(Self::ExpandableBlockQuote),
            "textEntityTypeTextUrl" => Some(Self::TextUrl {
                url: value
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "textEntityTypeMention" => Some(Self::Mention),
            "textEntityTypeHashtag" => Some(Self::Hashtag),
            "textEntityTypeBotCommand" => Some(Self::BotCommand),
            "textEntityTypeCustomEmoji" => Some(Self::CustomEmoji {
                custom_emoji_id: json_i64(value.get("custom_emoji_id")).unwrap_or(0),
            }),
            _ => None,
        }
    }

    /// Converts this entity type back to a TDLib `textEntityType*` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        match self {
            Self::Bold => json!({ "@type": "textEntityTypeBold" }),
            Self::Italic => json!({ "@type": "textEntityTypeItalic" }),
            Self::Underline => json!({ "@type": "textEntityTypeUnderline" }),
            Self::Strikethrough => json!({ "@type": "textEntityTypeStrikethrough" }),
            Self::Spoiler => json!({ "@type": "textEntityTypeSpoiler" }),
            Self::Code => json!({ "@type": "textEntityTypeCode" }),
            Self::Pre { language } => {
                if language.is_empty() {
                    json!({ "@type": "textEntityTypePre" })
                } else {
                    json!({ "@type": "textEntityTypePre", "language": language })
                }
            }
            Self::PreCode { language } => {
                json!({ "@type": "textEntityTypePreCode", "language": language })
            }
            Self::BlockQuote => json!({ "@type": "textEntityTypeBlockQuote" }),
            Self::ExpandableBlockQuote => {
                json!({ "@type": "textEntityTypeExpandableBlockQuote" })
            }
            Self::TextUrl { url } => json!({ "@type": "textEntityTypeTextUrl", "url": url }),
            Self::Mention => json!({ "@type": "textEntityTypeMention" }),
            Self::Hashtag => json!({ "@type": "textEntityTypeHashtag" }),
            Self::BotCommand => json!({ "@type": "textEntityTypeBotCommand" }),
            Self::CustomEmoji { custom_emoji_id } => json!({
                "@type": "textEntityTypeCustomEmoji",
                "custom_emoji_id": custom_emoji_id.to_string(),
            }),
        }
    }
}

/// Positioned text formatting entity within a [`FormattedText`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEntity {
    /// UTF-16 code unit offset from the start of `text`.
    pub offset: i32,
    /// Length of the entity in UTF-16 code units.
    pub length: i32,
    /// Formatting or semantic type of this entity.
    pub entity_type: TextEntityType,
}

impl TextEntity {
    /// Parses a TDLib `textEntity` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let entity_type = value.get("type").and_then(TextEntityType::from_json)?;
        Some(Self {
            offset: value.get("offset").and_then(Value::as_i64).unwrap_or(0) as i32,
            length: value.get("length").and_then(Value::as_i64).unwrap_or(0) as i32,
            entity_type,
        })
    }

    /// Converts this entity into a TDLib `textEntity` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        json!({
            "@type": "textEntity",
            "offset": self.offset,
            "length": self.length,
            "type": self.entity_type.to_tdlib_json(),
        })
    }
}

/// Plain text paired with optional Telegram formatting entities.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormattedText {
    /// Plain UTF-8 text content.
    pub text: String,
    /// Non-overlapping or nested entity spans over `text`.
    #[serde(default)]
    pub entities: Vec<TextEntity>,
}

impl FormattedText {
    /// Creates an unformatted [`FormattedText`] from plain text.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            entities: Vec::new(),
        }
    }

    /// Parses a TDLib `formattedText` JSON object.
    pub fn from_json(value: &Value) -> Self {
        let text = value
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let entities = value
            .get("entities")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(TextEntity::from_json).collect())
            .unwrap_or_default();
        Self { text, entities }
    }

    /// Converts this formatted text into a TDLib `formattedText` JSON object.
    pub fn to_tdlib_json(&self) -> Value {
        json!({
            "@type": "formattedText",
            "text": self.text,
            "entities": self.entities.iter().map(TextEntity::to_tdlib_json).collect::<Vec<_>>(),
        })
    }
}

/// Individual inline keyboard button inside a [`ReplyMarkup`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InlineKeyboardButton {
    /// Button that triggers a callback query with base64-encoded payload data.
    Callback {
        /// Visible button label.
        text: String,
        /// Base64-encoded callback payload data.
        data: String,
    },
    /// Button that opens an external or Telegram URL.
    Url {
        /// Visible button label.
        text: String,
        /// Target URL.
        url: String,
    },
    /// Button that switches to inline query mode.
    SwitchInline {
        /// Visible button label.
        text: String,
        /// Pre-filled inline query string.
        query: String,
    },
}

impl InlineKeyboardButton {
    /// Parses a TDLib `inlineKeyboardButton` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        let text = value.get("text").and_then(Value::as_str)?.to_string();
        let btn_type = value.get("type")?;
        match btn_type.get("@type").and_then(Value::as_str)? {
            "inlineKeyboardButtonTypeCallback" => Some(Self::Callback {
                text,
                data: btn_type
                    .get("data")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "inlineKeyboardButtonTypeUrl" => Some(Self::Url {
                text,
                url: btn_type
                    .get("url")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            "inlineKeyboardButtonTypeSwitchInline" => Some(Self::SwitchInline {
                text,
                query: btn_type
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            _ => None,
        }
    }
}

/// Reply markup attached to a Telegram message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReplyMarkup {
    /// Grid of inline keyboard buttons displayed directly under a message.
    InlineKeyboard {
        /// Rows of buttons.
        rows: Vec<Vec<InlineKeyboardButton>>,
    },
    /// Removes an active custom keyboard.
    RemoveKeyboard {
        /// Whether removal applies only to personal replies.
        is_personal: bool,
    },
    /// Forces a reply interface in the client.
    ForceReply {
        /// Optional composer placeholder text.
        input_field_placeholder: String,
    },
}

impl ReplyMarkup {
    /// Parses a TDLib `replyMarkup*` JSON object.
    pub fn from_json(value: &Value) -> Option<Self> {
        match value.get("@type").and_then(Value::as_str)? {
            "replyMarkupInlineKeyboard" => {
                let rows = value
                    .get("rows")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .filter_map(Value::as_array)
                            .map(|row| {
                                row.iter()
                                    .filter_map(InlineKeyboardButton::from_json)
                                    .collect()
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Some(Self::InlineKeyboard { rows })
            }
            "replyMarkupRemoveKeyboard" => Some(Self::RemoveKeyboard {
                is_personal: value
                    .get("is_personal")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            }),
            "replyMarkupForceReply" => Some(Self::ForceReply {
                input_field_placeholder: value
                    .get("input_field_placeholder")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            }),
            _ => None,
        }
    }
}

/// Structured content block inside a TDLib 1.8.71 `RichMessage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RichMessageBlock {
    /// Paragraph block with rich text.
    Paragraph {
        /// Plain or extracted text representation of the paragraph.
        text: String,
    },
    /// Heading block with level and text.
    Heading {
        /// Heading level (1-6).
        level: u8,
        /// Heading text.
        text: String,
    },
    /// Preformatted code block.
    Preformatted {
        /// Code text content.
        text: String,
        /// Optional language label.
        language: String,
    },
    /// Blockquote section.
    BlockQuote {
        /// Quoted text content.
        text: String,
        /// Optional attribution caption.
        caption: String,
    },
    /// Horizontal visual separator.
    Divider,
    /// Unrecognized or future TDLib block preserved verbatim.
    Raw {
        /// Original `@type` tag when present.
        block_type: String,
        /// Raw JSON value.
        raw: Value,
    },
}

impl RichMessageBlock {
    /// Parses a TDLib `pageBlock*` / `richText*` block JSON object.
    pub fn from_json(value: &Value) -> Self {
        let block_type = value
            .get("@type")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        match block_type.as_str() {
            "pageBlockParagraph" | "richBlockParagraph" => Self::Paragraph {
                text: extract_rich_text(value.get("text")),
            },
            "pageBlockTitle" | "pageBlockHeader" | "pageBlockSubheader" => {
                let level = match block_type.as_str() {
                    "pageBlockTitle" => 1,
                    "pageBlockHeader" => 2,
                    _ => 3,
                };
                Self::Heading {
                    level,
                    text: extract_rich_text(
                        value
                            .get("title")
                            .or_else(|| value.get("header"))
                            .or_else(|| value.get("subheader"))
                            .or_else(|| value.get("text")),
                    ),
                }
            }
            "pageBlockPreformatted" => Self::Preformatted {
                text: extract_rich_text(value.get("text")),
                language: value
                    .get("language")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
            },
            "pageBlockBlockQuote" => Self::BlockQuote {
                text: extract_rich_text(value.get("text")),
                caption: extract_rich_text(value.get("credit")),
            },
            "pageBlockDivider" => Self::Divider,
            _ => Self::Raw {
                block_type,
                raw: value.clone(),
            },
        }
    }
}

fn extract_rich_text(value: Option<&Value>) -> String {
    let Some(v) = value else {
        return String::new();
    };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(s) = v.get("text").and_then(Value::as_str) {
        return s.to_string();
    }
    if let Some(nested) = v.get("text") {
        return extract_rich_text(Some(nested));
    }
    if let Some(arr) = v.get("texts").and_then(Value::as_array) {
        return arr
            .iter()
            .map(|item| extract_rich_text(Some(item)))
            .collect::<Vec<_>>()
            .join("");
    }
    String::new()
}
