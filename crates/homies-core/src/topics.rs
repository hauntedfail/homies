//! Supergroup Forum and Bot Threaded Mode topic manager with deletion inference and
//! recoverable `BOT_TOPIC_WRONG_HOME` degradation.

use std::collections::{BTreeMap, BTreeSet};

use homies_tdlib::{ForumTopicInfo, TdError, UserTypeBot};

use crate::dto::TopicView;
use crate::error::{CoreError, CoreResult};

/// Non-deletable General topic identifier defined by Telegram Forums.
pub const GENERAL_TOPIC_ID: i64 = 1;

/// Manages topics for both Supergroup Forums and Bot Threaded Mode private chats.
#[derive(Debug, Clone, Default)]
pub struct TopicManager {
    topics: BTreeMap<i64, BTreeMap<i64, TopicView>>,
    bot_capabilities: BTreeMap<i64, UserTypeBot>,
    degraded_bot_chats: BTreeSet<i64>,
}

impl TopicManager {
    /// Creates an empty topic manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records TDLib 1.8.71 `userTypeBot` topic capabilities for a private bot chat.
    pub fn register_bot_capabilities(&mut self, chat_id: i64, bot: UserTypeBot) {
        self.bot_capabilities.insert(chat_id, bot);
    }

    /// Returns stored `UserTypeBot` capabilities for `chat_id`, if registered.
    pub fn bot_capabilities(&self, chat_id: i64) -> Option<&UserTypeBot> {
        self.bot_capabilities.get(&chat_id)
    }

    /// Returns true when `chat_id` has degraded to flat mode after `BOT_TOPIC_WRONG_HOME`.
    pub fn is_degraded_flat_mode(&self, chat_id: i64) -> bool {
        self.degraded_bot_chats.contains(&chat_id)
    }

    /// Returns true if the current user is allowed to create topics in `chat_id`.
    pub fn can_create_topic(&self, chat_id: i64, is_supergroup_forum: bool) -> bool {
        if self.is_degraded_flat_mode(chat_id) {
            return false;
        }
        if is_supergroup_forum {
            return true;
        }
        self.bot_capabilities
            .get(&chat_id)
            .map(|bot| bot.has_topics && bot.allows_users_to_create_topics)
            .unwrap_or(false)
    }

    /// Returns true when the UI should render a topic sidebar for `chat_id`.
    pub fn has_topic_sidebar(&self, chat_id: i64, is_supergroup_forum: bool) -> bool {
        if self.is_degraded_flat_mode(chat_id) {
            return false;
        }
        if is_supergroup_forum {
            return true;
        }
        self.bot_capabilities
            .get(&chat_id)
            .map(|bot| bot.has_topics && bot.has_topic_sidebar)
            .unwrap_or(false)
    }

    /// Validates that a topic deletion request does not target the non-deletable General topic.
    pub fn validate_delete_topic(&self, message_thread_id: i64) -> CoreResult<()> {
        if message_thread_id == GENERAL_TOPIC_ID {
            return Err(CoreError::InvalidCommand(
                "General topic (id == 1) cannot be deleted".to_string(),
            ));
        }
        Ok(())
    }

    /// Inserts or updates a topic for `chat_id`, enforcing the General topic `id == 1` invariant.
    pub fn upsert_topic(&mut self, chat_id: i64, info: ForumTopicInfo) -> TopicView {
        let is_general = info.is_general || info.message_thread_id == GENERAL_TOPIC_ID;
        let is_deleted = !is_general && info.is_deleted;

        let view = TopicView {
            chat_id,
            message_thread_id: info.message_thread_id,
            name: info.name,
            icon_custom_emoji_id: info.icon_custom_emoji_id,
            is_general,
            is_closed: info.is_closed,
            is_pinned: info.is_pinned,
            is_hidden: info.is_hidden,
            is_deleted,
        };

        let chat_topics = self.topics.entry(chat_id).or_default();
        if is_deleted {
            chat_topics.remove(&view.message_thread_id);
        } else {
            chat_topics.insert(view.message_thread_id, view.clone());
        }
        view
    }

    /// Replaces or merges a loaded list of topics for `chat_id`.
    pub fn replace_topics(&mut self, chat_id: i64, infos: Vec<ForumTopicInfo>) -> Vec<TopicView> {
        let chat_topics = self.topics.entry(chat_id).or_default();
        chat_topics.clear();
        for info in infos {
            let _ = self.upsert_topic(chat_id, info);
        }
        self.topics_for_chat(chat_id)
    }

    /// Marks an existing topic as closed or reopened in local state.
    pub fn set_topic_closed(
        &mut self,
        chat_id: i64,
        message_thread_id: i64,
        is_closed: bool,
    ) -> Option<TopicView> {
        let topic = self.topics.get_mut(&chat_id)?.get_mut(&message_thread_id)?;
        topic.is_closed = is_closed;
        Some(topic.clone())
    }

    /// Updates the title and optional custom emoji icon of an existing topic in local state.
    pub fn edit_topic_local(
        &mut self,
        chat_id: i64,
        message_thread_id: i64,
        name: String,
        edit_icon_custom_emoji: bool,
        icon_custom_emoji_id: Option<i64>,
    ) -> Option<TopicView> {
        let topic = self.topics.get_mut(&chat_id)?.get_mut(&message_thread_id)?;
        topic.name = name;
        if edit_icon_custom_emoji {
            topic.icon_custom_emoji_id = icon_custom_emoji_id;
        }
        Some(topic.clone())
    }

    /// Explicitly removes a non-General topic and returns a deleted-topic marker.
    pub fn remove_topic(&mut self, chat_id: i64, message_thread_id: i64) -> CoreResult<TopicView> {
        self.validate_delete_topic(message_thread_id)?;
        let existing = self
            .topics
            .get_mut(&chat_id)
            .and_then(|map| map.remove(&message_thread_id));
        Ok(match existing {
            Some(mut topic) => {
                topic.is_deleted = true;
                topic
            }
            None => TopicView {
                chat_id,
                message_thread_id,
                name: String::new(),
                icon_custom_emoji_id: None,
                is_general: false,
                is_closed: false,
                is_pinned: false,
                is_hidden: false,
                is_deleted: true,
            },
        })
    }

    /// Infers topic deletion when `updateDeleteMessages` deletes a non-General topic's root
    /// message (`message_id == message_thread_id`), removing the topic and emitting a deleted marker.
    pub fn apply_deleted_messages(&mut self, chat_id: i64, message_ids: &[i64]) -> Vec<TopicView> {
        let Some(chat_topics) = self.topics.get_mut(&chat_id) else {
            return Vec::new();
        };

        let mut deleted = Vec::new();
        for &msg_id in message_ids {
            if msg_id == GENERAL_TOPIC_ID {
                continue;
            }
            let is_non_general = chat_topics
                .get(&msg_id)
                .map(|t| !t.is_general)
                .unwrap_or(false);
            if is_non_general {
                if let Some(mut topic) = chat_topics.remove(&msg_id) {
                    topic.is_deleted = true;
                    deleted.push(topic);
                }
            }
        }
        deleted
    }

    /// Handles TDLib `BOT_TOPIC_WRONG_HOME` errors by degrading `chat_id` cleanly into flat mode
    /// and returning a recoverable notice without crashing.
    pub fn handle_bot_topic_error(&mut self, chat_id: i64, err: &TdError) -> Option<String> {
        if !err.is_bot_topic_wrong_home() {
            return None;
        }
        self.degraded_bot_chats.insert(chat_id);
        Some(format!(
            "Bot chat {chat_id} degraded to flat mode after recoverable error: {err}"
        ))
    }

    /// Returns active topics for `chat_id` sorted with General first, then pinned, then thread ID.
    pub fn topics_for_chat(&self, chat_id: i64) -> Vec<TopicView> {
        let mut list: Vec<TopicView> = self
            .topics
            .get(&chat_id)
            .map(|map| map.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| {
            b.is_general
                .cmp(&a.is_general)
                .then_with(|| b.is_pinned.cmp(&a.is_pinned))
                .then_with(|| a.message_thread_id.cmp(&b.message_thread_id))
        });
        list
    }

    /// Returns all active topics grouped by `chat_id`.
    pub fn all_topics(&self) -> BTreeMap<i64, Vec<TopicView>> {
        self.topics
            .keys()
            .map(|&chat_id| (chat_id, self.topics_for_chat(chat_id)))
            .collect()
    }

    /// Returns all bot chat IDs currently operating in degraded flat mode.
    pub fn degraded_chats(&self) -> Vec<i64> {
        self.degraded_bot_chats.iter().copied().collect()
    }
}
