//! Secret Chats, Forum & Bot Topics, and Channel Sponsored Messages handlers on [`HomiesEngine`].

use std::path::Path;

use homies_tdlib::{SecretChat, SecretChatState, TdTransport};
use serde_json::json;

use crate::dto::CoreEvent;
use crate::engine::HomiesEngine;
use crate::error::CoreResult;
use crate::secret_chat::compute_fingerprint_from_encoded;
use crate::state_tdlib::summarize_chat;

impl<T: TdTransport + 'static> HomiesEngine<T> {
    pub(crate) async fn handle_create_secret_chat(&self, user_id: i64) -> CoreResult<CoreEvent> {
        let chat = match self.td_client.create_new_secret_chat(user_id).await {
            Ok(chat) => chat,
            Err(err) => return Err(self.fail_telegram(None, err).await),
        };
        let summary = {
            let mut state = self.state.write().await;
            let summary = state.upsert_chat(chat);
            if let Some(acc_id) = state.active_account_id.clone() {
                if let Ok(store) = self.store.lock() {
                    let _ = store.save_chat(&acc_id, &summary);
                }
            }
            summary
        };
        let ev = CoreEvent::ChatUpdated { chat: summary };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_close_secret_chat(
        &self,
        secret_chat_id: i32,
        chat_id: Option<i64>,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self.td_client.close_secret_chat(secret_chat_id).await {
            return Err(self.fail_telegram(chat_id, err).await);
        }
        let resolved_chat_id = match chat_id {
            Some(id) => Some(id),
            None => self
                .state
                .read()
                .await
                .find_chat_id_for_secret_chat(secret_chat_id),
        };
        if let Some(cid) = resolved_chat_id {
            let _ = self.media_guard.wipe_chat_media(cid)?;
        }
        let secret_chat = {
            let mut state = self.state.write().await;
            let entry = state
                .secret_chats
                .entry(secret_chat_id)
                .or_insert_with(|| SecretChat {
                    id: secret_chat_id,
                    user_id: 0,
                    state: SecretChatState::Closed,
                    is_outbound: true,
                    key_hash: String::new(),
                    layer: 0,
                });
            entry.state = SecretChatState::Closed;
            entry.clone()
        };
        let ev = CoreEvent::SecretChatUpdated { secret_chat };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_set_auto_delete(&self, chat_id: i64, ttl: i32) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .set_chat_message_auto_delete_time(chat_id, ttl)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state.chats.get_mut(&chat_id).map(|rec| {
                rec.chat.message_auto_delete_time = ttl;
                summarize_chat(rec)
            })
        };
        if let Some(chat) = updated {
            let ev = CoreEvent::ChatUpdated { chat };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "set_chat_auto_delete_time",
                json!({ "chat_id": chat_id, "ttl": ttl }),
            ))
        }
    }

    pub(crate) async fn handle_inspect_secret_fingerprint(
        &self,
        secret_chat_id: i32,
    ) -> CoreResult<CoreEvent> {
        let secret = match self.td_client.get_secret_chat(secret_chat_id).await {
            Ok(sc) => sc,
            Err(err) => return Err(self.fail_telegram(None, err).await),
        };
        let fingerprint = compute_fingerprint_from_encoded(&secret.key_hash);
        {
            let mut state = self.state.write().await;
            state.secret_chats.insert(secret.id, secret);
            state
                .secret_fingerprints
                .insert(secret_chat_id, fingerprint.clone());
        }
        let ev = CoreEvent::SecretFingerprintReady {
            secret_chat_id,
            fingerprint,
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_ingest_secret_media(
        &self,
        chat_id: i64,
        media_id: String,
        mime_type: String,
        plaintext_path: String,
        td_file_id: Option<i32>,
    ) -> CoreResult<CoreEvent> {
        let entry = self.media_guard.ingest_secret_file(
            chat_id,
            &media_id,
            &mime_type,
            Path::new(&plaintext_path),
        )?;
        if let Some(file_id) = td_file_id {
            let _ = self.td_client.delete_file(file_id).await;
        }
        Ok(self.emit_ack(
            "ingest_secret_media",
            json!({
                "chat_id": chat_id,
                "media_id": entry.media_id,
                "mime_type": entry.mime_type,
                "plaintext_len": entry.plaintext_len,
                "vaulted": true,
            }),
        ))
    }

    pub(crate) async fn handle_load_forum_topics(
        &self,
        chat_id: i64,
        query: String,
        limit: i32,
    ) -> CoreResult<CoreEvent> {
        let topics = match self
            .td_client
            .get_forum_topics(chat_id, &query, 0, 0, 0, limit)
            .await
        {
            Ok(list) => list,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        let snapshot = {
            let mut state = self.state.write().await;
            state.topics.replace_topics(chat_id, topics);
            state.snapshot()
        };
        let ev = CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_create_forum_topic(
        &self,
        chat_id: i64,
        name: String,
        icon_custom_emoji_id: Option<i64>,
    ) -> CoreResult<CoreEvent> {
        match self
            .td_client
            .create_forum_topic(chat_id, &name, icon_custom_emoji_id)
            .await
        {
            Ok(info) => {
                let topic = {
                    let mut state = self.state.write().await;
                    state.topics.upsert_topic(chat_id, info)
                };
                let ev = CoreEvent::TopicUpdated { chat_id, topic };
                self.emit(ev.clone());
                Ok(ev)
            }
            Err(err) if err.is_bot_topic_wrong_home() => {
                let reason = {
                    let mut state = self.state.write().await;
                    state
                        .topics
                        .handle_bot_topic_error(chat_id, &err)
                        .unwrap_or_else(|| err.to_string())
                };
                let ev = CoreEvent::BotTopicDegraded { chat_id, reason };
                self.emit(ev.clone());
                Ok(ev)
            }
            Err(err) => Err(self.fail_telegram(Some(chat_id), err).await),
        }
    }

    pub(crate) async fn handle_edit_forum_topic(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        name: String,
        edit_icon_custom_emoji: bool,
        icon_custom_emoji_id: Option<i64>,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .edit_forum_topic(
                chat_id,
                message_thread_id,
                &name,
                edit_icon_custom_emoji,
                icon_custom_emoji_id,
            )
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state.topics.edit_topic_local(
                chat_id,
                message_thread_id,
                name,
                edit_icon_custom_emoji,
                icon_custom_emoji_id,
            )
        };
        if let Some(topic) = updated {
            let ev = CoreEvent::TopicUpdated { chat_id, topic };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "edit_forum_topic",
                json!({ "chat_id": chat_id, "message_thread_id": message_thread_id }),
            ))
        }
    }

    pub(crate) async fn handle_toggle_topic_closed(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        is_closed: bool,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .toggle_forum_topic_is_closed(chat_id, message_thread_id, is_closed)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state
                .topics
                .set_topic_closed(chat_id, message_thread_id, is_closed)
        };
        if let Some(topic) = updated {
            let ev = CoreEvent::TopicUpdated { chat_id, topic };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "toggle_topic_closed",
                json!({
                    "chat_id": chat_id,
                    "message_thread_id": message_thread_id,
                    "is_closed": is_closed
                }),
            ))
        }
    }

    pub(crate) async fn handle_delete_forum_topic(
        &self,
        chat_id: i64,
        message_thread_id: i64,
    ) -> CoreResult<CoreEvent> {
        {
            let state = self.state.read().await;
            state.topics.validate_delete_topic(message_thread_id)?;
        }
        if let Err(err) = self
            .td_client
            .delete_forum_topic(chat_id, message_thread_id)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let deleted = {
            let mut state = self.state.write().await;
            state.topics.remove_topic(chat_id, message_thread_id)?
        };
        let ev = CoreEvent::TopicUpdated {
            chat_id,
            topic: deleted,
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_load_sponsored_messages(&self, chat_id: i64) -> CoreResult<CoreEvent> {
        let messages = match self.td_client.get_chat_sponsored_messages(chat_id).await {
            Ok(list) => list,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        let views = {
            let mut state = self.state.write().await;
            state.set_sponsored_messages(chat_id, messages)
        };
        let ev = CoreEvent::SponsoredMessagesLoaded {
            chat_id,
            messages: views,
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_view_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
        from_fullscreen: bool,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .click_chat_sponsored_message(chat_id, message_id, is_media_click, from_fullscreen)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated_views = {
            let mut state = self.state.write().await;
            state.mark_sponsored_viewed(chat_id, message_id);
            state
                .sponsored_messages
                .get(&chat_id)
                .cloned()
                .unwrap_or_default()
        };
        self.emit(CoreEvent::SponsoredMessagesLoaded {
            chat_id,
            messages: updated_views,
        });
        Ok(self.emit_ack(
            "view_sponsored_message",
            json!({ "chat_id": chat_id, "message_id": message_id, "viewed": true }),
        ))
    }
}
