//! Typed message content variants including media, polls, service events, and RichMessage.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::entities::{FormattedText, RichMessageBlock};
use super::message::PollData;
use super::{json_bool, json_i32, json_string};

/// All in-scope Telegram message content payloads, including TDLib 1.8.71 `RichMessage`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MessageContent {
    /// Plain or formatted text message.
    Text {
        /// Message formatted text body.
        text: FormattedText,
    },
    /// Photo attachment with optional caption.
    Photo {
        /// File identifier of the highest-resolution photo size.
        file_id: i32,
        /// Optional caption text.
        caption: FormattedText,
        /// True if hidden behind a media spoiler.
        has_spoiler: bool,
    },
    /// Video attachment with optional caption.
    Video {
        /// TDLib file identifier.
        file_id: i32,
        /// Duration in seconds.
        duration: i32,
        /// Optional caption text.
        caption: FormattedText,
        /// True if hidden behind a media spoiler.
        has_spoiler: bool,
    },
    /// Animated GIF / MPEG-4 animation.
    Animation {
        /// TDLib file identifier.
        file_id: i32,
        /// Duration in seconds.
        duration: i32,
        /// Optional caption text.
        caption: FormattedText,
    },
    /// Voice note with waveform and duration.
    VoiceNote {
        /// TDLib file identifier.
        file_id: i32,
        /// Duration in seconds.
        duration: i32,
        /// Base64-encoded waveform bytes.
        waveform: String,
        /// Optional caption text.
        caption: FormattedText,
    },
    /// Audio track attachment.
    Audio {
        /// TDLib file identifier.
        file_id: i32,
        /// Duration in seconds.
        duration: i32,
        /// Track title.
        title: String,
        /// Performer name.
        performer: String,
        /// Optional caption text.
        caption: FormattedText,
    },
    /// Arbitrary document or file attachment.
    Document {
        /// TDLib file identifier.
        file_id: i32,
        /// Original file name reported by Telegram.
        file_name: String,
        /// MIME type string.
        mime_type: String,
        /// Optional caption text.
        caption: FormattedText,
    },
    /// Static, animated, or video sticker.
    Sticker {
        /// TDLib file identifier.
        file_id: i32,
        /// Associated fallback Unicode emoji.
        emoji: String,
        /// Sticker width in pixels.
        width: i32,
        /// Sticker height in pixels.
        height: i32,
    },
    /// Interactive Telegram poll or quiz.
    Poll {
        /// Poll details and option counts.
        poll: PollData,
    },
    /// Geographic coordinate pin.
    Location {
        /// Latitude in degrees.
        latitude: f64,
        /// Longitude in degrees.
        longitude: f64,
    },
    /// TDLib 1.8.71 structured rich message composed of page/rich blocks.
    RichMessage {
        /// Ordered rich content blocks.
        blocks: Vec<RichMessageBlock>,
        /// True when the rich message uses right-to-left layout.
        is_rtl: bool,
        /// True when the full block sequence is loaded.
        is_full: bool,
    },
    /// Service event: chat title changed.
    ChatChangeTitle {
        /// New chat title.
        title: String,
    },
    /// Service event: forum or bot topic created.
    ForumTopicCreated {
        /// Created topic name.
        name: String,
    },
    /// Service event: forum or bot topic edited.
    ForumTopicEdited {
        /// Updated topic name.
        name: String,
    },
    /// Service event: peer took a screenshot (critical in Secret Chats).
    ScreenshotTaken,
    /// Service event: chat auto-delete / self-destruct TTL changed.
    ChatSetMessageAutoDeleteTime {
        /// New TTL in seconds (`0` disables auto-delete).
        message_auto_delete_time: i32,
    },
    /// Fallback for out-of-scope or unrecognized TDLib message content variants.
    Unsupported,
}

impl MessageContent {
    /// Parses a TDLib `message*` content JSON object into [`MessageContent`].
    pub fn from_json(value: &Value) -> Self {
        match value.get("@type").and_then(Value::as_str) {
            Some("messageText") => Self::Text {
                text: value
                    .get("text")
                    .map(FormattedText::from_json)
                    .unwrap_or_default(),
            },
            Some("messagePhoto") => {
                let file_id = value
                    .get("photo")
                    .and_then(|p| p.get("sizes"))
                    .and_then(Value::as_array)
                    .and_then(|sizes| sizes.last())
                    .and_then(|s| s.get("photo"))
                    .and_then(|f| json_i32(f.get("id")))
                    .unwrap_or(0);
                Self::Photo {
                    file_id,
                    caption: parse_caption(value),
                    has_spoiler: json_bool(value.get("has_spoiler")),
                }
            }
            Some("messageVideo") => {
                let video = value.get("video");
                Self::Video {
                    file_id: nested_file_id(video, "video"),
                    duration: video.and_then(|v| json_i32(v.get("duration"))).unwrap_or(0),
                    caption: parse_caption(value),
                    has_spoiler: json_bool(value.get("has_spoiler")),
                }
            }
            Some("messageAnimation") => {
                let anim = value.get("animation");
                Self::Animation {
                    file_id: nested_file_id(anim, "animation"),
                    duration: anim.and_then(|v| json_i32(v.get("duration"))).unwrap_or(0),
                    caption: parse_caption(value),
                }
            }
            Some("messageVoiceNote") => {
                let voice = value.get("voice_note");
                Self::VoiceNote {
                    file_id: nested_file_id(voice, "voice"),
                    duration: voice.and_then(|v| json_i32(v.get("duration"))).unwrap_or(0),
                    waveform: voice
                        .map(|v| json_string(v.get("waveform")))
                        .unwrap_or_default(),
                    caption: parse_caption(value),
                }
            }
            Some("messageAudio") => {
                let audio = value.get("audio");
                Self::Audio {
                    file_id: nested_file_id(audio, "audio"),
                    duration: audio.and_then(|v| json_i32(v.get("duration"))).unwrap_or(0),
                    title: audio
                        .map(|v| json_string(v.get("title")))
                        .unwrap_or_default(),
                    performer: audio
                        .map(|v| json_string(v.get("performer")))
                        .unwrap_or_default(),
                    caption: parse_caption(value),
                }
            }
            Some("messageDocument") => {
                let doc = value.get("document");
                Self::Document {
                    file_id: nested_file_id(doc, "document"),
                    file_name: doc
                        .map(|v| json_string(v.get("file_name")))
                        .unwrap_or_default(),
                    mime_type: doc
                        .map(|v| json_string(v.get("mime_type")))
                        .unwrap_or_default(),
                    caption: parse_caption(value),
                }
            }
            Some("messageSticker") => {
                let sticker = value.get("sticker");
                Self::Sticker {
                    file_id: nested_file_id(sticker, "sticker"),
                    emoji: sticker
                        .map(|v| json_string(v.get("emoji")))
                        .unwrap_or_default(),
                    width: sticker.and_then(|v| json_i32(v.get("width"))).unwrap_or(0),
                    height: sticker.and_then(|v| json_i32(v.get("height"))).unwrap_or(0),
                }
            }
            Some("messagePoll") => Self::Poll {
                poll: value
                    .get("poll")
                    .map(PollData::from_json)
                    .unwrap_or_else(|| PollData::from_json(value)),
            },
            Some("messageLocation") => {
                let loc = value.get("location").unwrap_or(value);
                Self::Location {
                    latitude: loc.get("latitude").and_then(Value::as_f64).unwrap_or(0.0),
                    longitude: loc.get("longitude").and_then(Value::as_f64).unwrap_or(0.0),
                }
            }
            Some("messageRichMessage") | Some("richMessage") => {
                let container = value.get("rich_message").unwrap_or(value);
                let blocks = container
                    .get("blocks")
                    .or_else(|| container.get("page_blocks"))
                    .and_then(Value::as_array)
                    .map(|items| items.iter().map(RichMessageBlock::from_json).collect())
                    .unwrap_or_default();
                Self::RichMessage {
                    blocks,
                    is_rtl: json_bool(container.get("is_rtl")),
                    is_full: json_bool(container.get("is_full")),
                }
            }
            Some("messageChatChangeTitle") => Self::ChatChangeTitle {
                title: json_string(value.get("title")),
            },
            Some("messageForumTopicCreated") => Self::ForumTopicCreated {
                name: json_string(value.get("name")),
            },
            Some("messageForumTopicEdited") => Self::ForumTopicEdited {
                name: json_string(value.get("name")),
            },
            Some("messageScreenshotTaken") => Self::ScreenshotTaken,
            Some("messageChatSetMessageAutoDeleteTime") => Self::ChatSetMessageAutoDeleteTime {
                message_auto_delete_time: json_i32(value.get("message_auto_delete_time"))
                    .unwrap_or(0),
            },
            _ => Self::Unsupported,
        }
    }
}

fn parse_caption(value: &Value) -> FormattedText {
    value
        .get("caption")
        .map(FormattedText::from_json)
        .unwrap_or_default()
}

fn nested_file_id(container: Option<&Value>, file_field: &str) -> i32 {
    container
        .and_then(|c| c.get(file_field))
        .and_then(|f| json_i32(f.get("id")))
        .unwrap_or(0)
}
