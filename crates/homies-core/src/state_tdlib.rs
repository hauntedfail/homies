//! Plane A (Telegram TDLib) update reducer and chat summary helpers for [`AppState`].

use homies_tdlib::{
    ChatList, ChatType, ConnectionState, Message, MessageContent, SecretChatState, TdUpdate,
};

use crate::dto::{ChatSummary, CoreEvent};
use crate::secret_chat::compute_fingerprint_from_encoded;
use crate::state::{AppState, ChatRecord, MAX_VIEWPORT_MESSAGES};

impl AppState {
    /// Pure reducer applying a Plane A [`TdUpdate`] into `AppState`.
    pub fn apply_td_update(&mut self, update: TdUpdate) -> Vec<CoreEvent> {
        match update {
            TdUpdate::AuthorizationState(state) => {
                let account_id = self
                    .active_account_id
                    .clone()
                    .unwrap_or_else(|| "default".to_string());
                if let Some(acc) = self.accounts.get_mut(&account_id) {
                    acc.auth_state = state.clone();
                }
                vec![CoreEvent::AuthStateChanged { account_id, state }]
            }
            TdUpdate::NewChat(chat) => {
                let summary = self.upsert_chat(chat);
                vec![CoreEvent::ChatUpdated { chat: summary }]
            }
            TdUpdate::ChatLastMessage {
                chat_id,
                last_message,
                positions,
            } => {
                if let Some(record) = self.chats.get_mut(&chat_id) {
                    record.last_message = last_message;
                    if !positions.is_empty() {
                        record.chat.positions = positions;
                        record.chat.is_pinned =
                            record.chat.positions.iter().any(|p| p.is_pinned);
                    }
                    return vec![CoreEvent::ChatUpdated {
                        chat: summarize_chat(record),
                    }];
                }
                Vec::new()
            }
            TdUpdate::ChatPosition { chat_id, position } => {
                if let Some(record) = self.chats.get_mut(&chat_id) {
                    record.chat.positions.retain(|p| p.list != position.list);
                    if position.order != 0 {
                        record.chat.positions.push(position);
                    }
                    record.chat.is_pinned = record.chat.positions.iter().any(|p| p.is_pinned);
                    return vec![CoreEvent::ChatUpdated {
                        chat: summarize_chat(record),
                    }];
                }
                Vec::new()
            }
            TdUpdate::ChatReadInbox {
                chat_id,
                last_read_inbox_message_id,
                unread_count,
            } => {
                if let Some(record) = self.chats.get_mut(&chat_id) {
                    record.chat.last_read_inbox_message_id = last_read_inbox_message_id;
                    record.chat.unread_count = unread_count;
                    return vec![CoreEvent::ChatUpdated {
                        chat: summarize_chat(record),
                    }];
                }
                Vec::new()
            }
            TdUpdate::ChatReadOutbox {
                chat_id,
                last_read_outbox_message_id,
            } => {
                if let Some(record) = self.chats.get_mut(&chat_id) {
                    record.chat.last_read_outbox_message_id = last_read_outbox_message_id;
                    return vec![CoreEvent::ChatUpdated {
                        chat: summarize_chat(record),
                    }];
                }
                Vec::new()
            }
            TdUpdate::ChatDraftMessage {
                chat_id,
                draft_message,
                positions,
            } => {
                if let Some(record) = self.chats.get_mut(&chat_id) {
                    record.draft_text = draft_message.map(|d| d.text.text);
                    if !positions.is_empty() {
                        record.chat.positions = positions;
                    }
                    return vec![CoreEvent::ChatUpdated {
                        chat: summarize_chat(record),
                    }];
                }
                Vec::new()
            }
            TdUpdate::NewMessage(msg) => self.apply_new_message(msg),
            TdUpdate::MessageContent {
                chat_id,
                message_id,
                new_content,
            } => {
                if self.open_chat_id == Some(chat_id) {
                    if let Some(existing) = self
                        .open_chat_messages
                        .iter_mut()
                        .find(|m| m.id == message_id)
                    {
                        existing.content = new_content;
                        return vec![self.messages_updated_event(chat_id)];
                    }
                }
                Vec::new()
            }
            TdUpdate::MessageEdited {
                chat_id,
                message_id,
                edit_date,
                reply_markup,
            } => {
                if self.open_chat_id == Some(chat_id) {
                    if let Some(existing) = self
                        .open_chat_messages
                        .iter_mut()
                        .find(|m| m.id == message_id)
                    {
                        existing.edit_date = edit_date;
                        if reply_markup.is_some() {
                            existing.reply_markup = reply_markup;
                        }
                        return vec![self.messages_updated_event(chat_id)];
                    }
                }
                Vec::new()
            }
            TdUpdate::DeleteMessages {
                chat_id,
                message_ids,
                ..
            } => {
                let mut events = Vec::new();
                if self.open_chat_id == Some(chat_id) {
                    let before = self.open_chat_messages.len();
                    self.open_chat_messages
                        .retain(|m| !message_ids.contains(&m.id));
                    if self.open_chat_messages.len() != before {
                        self.open_chat_oldest_message_id =
                            self.open_chat_messages.first().map(|m| m.id);
                        events.push(self.messages_updated_event(chat_id));
                    }
                }
                for deleted_topic in self.topics.apply_deleted_messages(chat_id, &message_ids) {
                    events.push(CoreEvent::TopicUpdated {
                        chat_id,
                        topic: deleted_topic,
                    });
                }
                events
            }
            TdUpdate::SecretChat(secret_chat) => {
                let secret_id = secret_chat.id;
                let should_fp = !secret_chat.key_hash.is_empty()
                    || secret_chat.state == SecretChatState::Ready;
                let fp = if should_fp {
                    let computed = compute_fingerprint_from_encoded(&secret_chat.key_hash);
                    self.secret_fingerprints.insert(secret_id, computed.clone());
                    Some(computed)
                } else {
                    None
                };
                self.secret_chats.insert(secret_id, secret_chat.clone());
                let mut events = vec![CoreEvent::SecretChatUpdated { secret_chat }];
                if let Some(fingerprint) = fp {
                    events.push(CoreEvent::SecretFingerprintReady {
                        secret_chat_id: secret_id,
                        fingerprint,
                    });
                }
                events
            }
            TdUpdate::ForumTopicInfo { chat_id, info } => {
                let topic = self.topics.upsert_topic(chat_id, info);
                vec![CoreEvent::TopicUpdated { chat_id, topic }]
            }
            TdUpdate::PendingTextMessage(pending) => {
                let draft = self.drafts.apply_pending_text(&pending);
                vec![CoreEvent::DraftStreamUpdated { draft }]
            }
            TdUpdate::ChatFolders { chat_folders, .. } => {
                self.folders = chat_folders;
                vec![CoreEvent::StateUpdated {
                    snapshot: Box::new(self.snapshot()),
                }]
            }
            TdUpdate::ConnectionState { state: conn_state } => {
                if let Some(active_id) = &self.active_account_id {
                    if let Some(acc) = self.accounts.get_mut(active_id) {
                        acc.connection_state = conn_state;
                    }
                }
                if conn_state == ConnectionState::Ready {
                    self.telegram_last_error = None;
                }
                vec![CoreEvent::StateUpdated {
                    snapshot: Box::new(self.snapshot()),
                }]
            }
            TdUpdate::File(info) => {
                let existing = self.media_files.get(&info.id);
                let vaulted = existing.and_then(|e| e.vault_media_id.clone());
                let mime = existing.and_then(|e| e.mime_type.clone());
                let view = crate::dto::MediaFileView {
                    file_id: info.id,
                    local_path: if vaulted.is_some() {
                        None
                    } else {
                        info.local_path.filter(|p| !p.is_empty())
                    },
                    vault_media_id: vaulted,
                    mime_type: mime,
                    size: info.size,
                    downloaded_size: info.downloaded_size,
                    is_downloading_active: info.is_downloading_active,
                    is_downloading_completed: info.is_downloading_completed,
                };
                self.media_files.insert(info.id, view.clone());
                vec![CoreEvent::MediaUpdated { file: view }]
            }
            TdUpdate::Unknown(_) => Vec::new(),
        }
    }

    fn apply_new_message(&mut self, msg: Message) -> Vec<CoreEvent> {
        let mut events = Vec::new();
        let chat_id = msg.chat_id;
        let _ = self.drafts.finalize_on_message(chat_id, msg.message_thread_id);

        if let Some(record) = self.chats.get_mut(&chat_id) {
            match &msg.content {
                MessageContent::ChatSetMessageAutoDeleteTime {
                    message_auto_delete_time,
                } => {
                    record.chat.message_auto_delete_time = *message_auto_delete_time;
                }
                MessageContent::ChatChangeTitle { title } => {
                    record.chat.title = title.clone();
                }
                _ => {}
            }
            record.last_message = Some(msg.clone());
            events.push(CoreEvent::ChatUpdated {
                chat: summarize_chat(record),
            });
        }

        if self.open_chat_id == Some(chat_id) {
            upsert_message_vec(&mut self.open_chat_messages, msg);
            self.open_chat_messages.sort_by_key(|m| m.id);
            if self.open_chat_messages.len() > MAX_VIEWPORT_MESSAGES {
                let overflow = self.open_chat_messages.len() - MAX_VIEWPORT_MESSAGES;
                self.open_chat_messages.drain(0..overflow);
                self.open_chat_has_more = true;
            }
            self.open_chat_oldest_message_id = self.open_chat_messages.first().map(|m| m.id);
            events.push(self.messages_updated_event(chat_id));
        }

        events
    }

    pub(crate) fn messages_updated_event(&self, chat_id: i64) -> CoreEvent {
        CoreEvent::MessagesUpdated {
            chat_id,
            messages: self.open_chat_messages.clone(),
            has_more_history: self.open_chat_has_more,
            oldest_message_id: self.open_chat_oldest_message_id,
        }
    }
}

pub(crate) fn upsert_message_vec(list: &mut Vec<Message>, msg: Message) {
    if let Some(slot) = list.iter_mut().find(|existing| existing.id == msg.id) {
        *slot = msg;
    } else {
        list.push(msg);
    }
}

/// Converts an internal [`ChatRecord`] into a serializable [`ChatSummary`].
pub fn summarize_chat(record: &ChatRecord) -> ChatSummary {
    let (is_secret, secret_chat_id) = match record.chat.chat_type {
        ChatType::Secret { secret_chat_id, .. } => (true, Some(secret_chat_id)),
        _ => (false, None),
    };
    let is_archived = record
        .chat
        .positions
        .iter()
        .any(|p| p.list == ChatList::Archive && p.order != 0);
    let last_message_preview = record
        .last_message
        .as_ref()
        .map(|m| preview_message_content(&m.content));
    let last_message_date = record.last_message.as_ref().map(|m| m.date);

    ChatSummary {
        id: record.chat.id,
        chat_type: record.chat.chat_type.clone(),
        title: record.chat.title.clone(),
        unread_count: record.chat.unread_count,
        last_message_preview,
        last_message_date,
        is_pinned: record.chat.is_pinned,
        is_archived,
        mute_for: record.chat.mute_for,
        message_auto_delete_time: record.chat.message_auto_delete_time,
        view_as_topics: record.chat.view_as_topics,
        is_secret,
        secret_chat_id,
        positions: record.chat.positions.clone(),
        draft_text: record.draft_text.clone(),
    }
}

fn preview_message_content(content: &MessageContent) -> String {
    match content {
        MessageContent::Text { text } => text.text.clone(),
        MessageContent::Photo { caption, .. } if !caption.text.is_empty() => caption.text.clone(),
        MessageContent::Photo { .. } => "[Photo]".to_string(),
        MessageContent::Video { .. } => "[Video]".to_string(),
        MessageContent::Animation { .. } => "[Animation]".to_string(),
        MessageContent::VoiceNote { .. } => "[Voice Note]".to_string(),
        MessageContent::Audio { title, .. } if !title.is_empty() => format!("[Audio: {title}]"),
        MessageContent::Audio { .. } => "[Audio]".to_string(),
        MessageContent::Document { file_name, .. } if !file_name.is_empty() => file_name.clone(),
        MessageContent::Document { .. } => "[Document]".to_string(),
        MessageContent::Sticker { emoji, .. } => format!("[Sticker {emoji}]"),
        MessageContent::Poll { poll } => format!("[Poll: {}]", poll.question),
        MessageContent::Location { .. } => "[Location]".to_string(),
        MessageContent::RichMessage { .. } => "[Rich Message]".to_string(),
        MessageContent::ChatChangeTitle { title } => format!("Chat renamed to {title}"),
        MessageContent::ForumTopicCreated { name } => format!("Topic created: {name}"),
        MessageContent::ForumTopicEdited { name } => format!("Topic renamed: {name}"),
        MessageContent::ScreenshotTaken => "Screenshot taken".to_string(),
        MessageContent::ChatSetMessageAutoDeleteTime {
            message_auto_delete_time,
        } => format!("Auto-delete timer set to {message_auto_delete_time}s"),
        MessageContent::Unsupported => "[Message]".to_string(),
    }
}
