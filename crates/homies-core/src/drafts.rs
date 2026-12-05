//! Flicker-free streaming draft and `<tg-thinking>` coalescer mitigating upstream Telegram `#26157`.

use std::collections::BTreeMap;

use homies_tdlib::{PendingTextMessage, RichMessageBlock};

use crate::dto::DraftStreamView;

const THINK_OPEN: &str = "<tg-thinking>";
const THINK_CLOSE: &str = "</tg-thinking>";

/// Parsed representation of `<tg-thinking>` blocks separated from visible message text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedThinking {
    /// Concatenated reasoning content found inside `<tg-thinking>` tags.
    pub thinking_text: String,
    /// User-visible text outside `<tg-thinking>` tags.
    pub visible_text: String,
    /// True if an opening `<tg-thinking>` tag has not yet been closed.
    pub thinking_open: bool,
}

/// Extracts XML-style `<tg-thinking>...</tg-thinking>` blocks into separate thinking and visible
/// buffers, handling unclosed streaming tags and trailing partial tag fragments gracefully.
pub fn parse_tg_thinking(raw: &str) -> ParsedThinking {
    let mut thinking = String::new();
    let mut visible = String::new();
    let mut in_thinking = false;
    let mut rest = raw;

    while !rest.is_empty() {
        if in_thinking {
            if let Some(end_idx) = rest.find(THINK_CLOSE) {
                append_segment(&mut thinking, &rest[..end_idx]);
                rest = &rest[end_idx + THINK_CLOSE.len()..];
                in_thinking = false;
            } else {
                let trimmed = trim_partial_tag_suffix(rest, THINK_CLOSE);
                append_segment(&mut thinking, trimmed);
                break;
            }
        } else if let Some(start_idx) = rest.find(THINK_OPEN) {
            visible.push_str(&rest[..start_idx]);
            rest = &rest[start_idx + THINK_OPEN.len()..];
            in_thinking = true;
        } else {
            let trimmed = trim_partial_tag_suffix(rest, THINK_OPEN);
            visible.push_str(trimmed);
            break;
        }
    }

    ParsedThinking {
        thinking_text: thinking.trim().to_string(),
        visible_text: visible.trim_start_matches(['\r', '\n']).to_string(),
        thinking_open: in_thinking,
    }
}

fn append_segment(target: &mut String, segment: &str) {
    if segment.is_empty() {
        return;
    }
    if !target.is_empty() && !target.ends_with('\n') && !segment.starts_with('\n') {
        target.push('\n');
    }
    target.push_str(segment);
}

fn trim_partial_tag_suffix<'a>(text: &'a str, tag: &str) -> &'a str {
    let max_probe = tag.len().saturating_sub(1).min(text.len());
    for probe_len in (1..=max_probe).rev() {
        let split_at = text.len() - probe_len;
        if text.is_char_boundary(split_at) && tag.starts_with(&text[split_at..]) {
            return &text[..split_at];
        }
    }
    text
}

/// Stateful, flicker-free coalescer for live streaming bot drafts (`updatePendingTextMessage`)
/// and TDLib 1.8.71 structured `RichMessage` updates.
#[derive(Debug, Clone, Default)]
pub struct DraftCoalescer {
    active: BTreeMap<(i64, i64), DraftStreamView>,
}

impl DraftCoalescer {
    /// Creates an empty draft coalescer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges an incoming `updatePendingTextMessage` in place without collapsing or rolling back
    /// content on duplicate or transient shorter echo frames for the same `draft_id`.
    pub fn apply_pending_text(&mut self, msg: &PendingTextMessage) -> DraftStreamView {
        let key = (msg.chat_id, msg.forum_topic_id);
        let incoming = msg.text.text.as_str();

        if let Some(existing) = self.active.get_mut(&key) {
            if existing.draft_id == msg.draft_id {
                // Ignore duplicate echoes and transient shorter rollbacks to prevent UI flicker.
                if incoming == existing.raw_text
                    || incoming.is_empty()
                    || incoming.len() < existing.raw_text.len()
                {
                    return existing.clone();
                }

                let parsed = parse_tg_thinking(incoming);
                existing.raw_text = incoming.to_string();
                existing.thinking_text = parsed.thinking_text;
                existing.visible_text = parsed.visible_text;
                existing.thinking_open = parsed.thinking_open;
                existing.revision += 1;
                return existing.clone();
            }
        }

        let parsed = parse_tg_thinking(incoming);
        let view = DraftStreamView {
            chat_id: msg.chat_id,
            forum_topic_id: msg.forum_topic_id,
            draft_id: msg.draft_id,
            raw_text: incoming.to_string(),
            thinking_text: parsed.thinking_text,
            visible_text: parsed.visible_text,
            thinking_open: parsed.thinking_open,
            rich_blocks: Vec::new(),
            revision: 1,
        };
        self.active.insert(key, view.clone());
        view
    }

    /// Merges structured `RichMessageBlock` updates in place for `(chat_id, draft_id)`.
    pub fn apply_rich_blocks(
        &mut self,
        chat_id: i64,
        draft_id: i64,
        blocks: &[RichMessageBlock],
    ) -> DraftStreamView {
        self.apply_rich_blocks_in_topic(chat_id, 0, draft_id, blocks)
    }

    /// Merges structured `RichMessageBlock` updates in place for a specific forum/bot topic.
    pub fn apply_rich_blocks_in_topic(
        &mut self,
        chat_id: i64,
        forum_topic_id: i64,
        draft_id: i64,
        blocks: &[RichMessageBlock],
    ) -> DraftStreamView {
        let key = (chat_id, forum_topic_id);
        let (derived_thinking, derived_visible, derived_raw) = summarize_rich_blocks(blocks);

        if let Some(existing) = self.active.get_mut(&key) {
            if existing.draft_id == draft_id {
                if blocks.is_empty() && !existing.rich_blocks.is_empty() {
                    return existing.clone();
                }
                if existing.rich_blocks == blocks {
                    return existing.clone();
                }

                existing.rich_blocks = blocks.to_vec();
                if derived_raw.len() >= existing.raw_text.len() {
                    existing.raw_text = derived_raw;
                }
                if derived_thinking.len() >= existing.thinking_text.len() {
                    existing.thinking_text = derived_thinking;
                }
                if derived_visible.len() >= existing.visible_text.len() {
                    existing.visible_text = derived_visible;
                }
                existing.revision += 1;
                return existing.clone();
            }
        }

        let view = DraftStreamView {
            chat_id,
            forum_topic_id,
            draft_id,
            raw_text: derived_raw,
            thinking_text: derived_thinking,
            visible_text: derived_visible,
            thinking_open: false,
            rich_blocks: blocks.to_vec(),
            revision: 1,
        };
        self.active.insert(key, view.clone());
        view
    }

    /// Clears the active streaming draft once the final committed message arrives.
    pub fn finalize_on_message(&mut self, chat_id: i64, thread_id: i64) -> Option<DraftStreamView> {
        self.active.remove(&(chat_id, thread_id))
    }

    /// Returns the active streaming draft for `(chat_id, thread_id)`, if present.
    pub fn get(&self, chat_id: i64, thread_id: i64) -> Option<&DraftStreamView> {
        self.active.get(&(chat_id, thread_id))
    }

    /// Returns all active streaming draft views in deterministic order.
    pub fn all_views(&self) -> Vec<DraftStreamView> {
        self.active.values().cloned().collect()
    }
}

fn summarize_rich_blocks(blocks: &[RichMessageBlock]) -> (String, String, String) {
    let mut thinking_parts = Vec::new();
    let mut visible_parts = Vec::new();
    let mut raw_parts = Vec::new();

    for block in blocks {
        match block {
            RichMessageBlock::Paragraph { text } => {
                raw_parts.push(text.clone());
                let parsed = parse_tg_thinking(text);
                if !parsed.thinking_text.is_empty() {
                    thinking_parts.push(parsed.thinking_text);
                }
                if !parsed.visible_text.is_empty() {
                    visible_parts.push(parsed.visible_text);
                }
            }
            RichMessageBlock::Heading { text, .. } => {
                raw_parts.push(text.clone());
                visible_parts.push(text.clone());
            }
            RichMessageBlock::Preformatted { text, .. } => {
                raw_parts.push(text.clone());
                visible_parts.push(text.clone());
            }
            RichMessageBlock::BlockQuote { text, .. } => {
                raw_parts.push(text.clone());
                visible_parts.push(text.clone());
            }
            RichMessageBlock::Divider => {}
            RichMessageBlock::Raw { block_type, raw } => {
                let text = raw
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string();
                if !text.is_empty() {
                    raw_parts.push(text.clone());
                    if block_type.to_ascii_lowercase().contains("thinking") {
                        thinking_parts.push(text);
                    } else {
                        visible_parts.push(text);
                    }
                }
            }
        }
    }

    (
        thinking_parts.join("\n"),
        visible_parts.join("\n"),
        raw_parts.join("\n"),
    )
}
