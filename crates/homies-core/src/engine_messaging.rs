//! Full messaging, reactions, polls, inline callback, and search dispatch on [`HomiesEngine`].

use homies_tdlib::{FormattedText, SendTextOptions, TdTransport, TextEntity};
use serde_json::json;

use crate::dto::CoreEvent;
use crate::engine::HomiesEngine;
use crate::error::CoreResult;

impl<T: TdTransport + 'static> HomiesEngine<T> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn handle_send_text(
        &self,
        chat_id: i64,
        text: String,
        entities: Vec<TextEntity>,
        reply_to_message_id: Option<i64>,
        quote_text: Option<FormattedText>,
        message_thread_id: i64,
        schedule_date: Option<i32>,
        disable_notification: bool,
    ) -> CoreResult<CoreEvent> {
        let effective_thread = {
            let state = self.state.read().await;
            if state.topics.is_degraded_flat_mode(chat_id) {
                0
            } else {
                message_thread_id
            }
        };

        let options = SendTextOptions {
            chat_id,
            message_thread_id: effective_thread,
            reply_to_message_id,
            quote_text,
            text: FormattedText { text, entities },
            schedule_date,
            disable_notification,
        };

        match self.td_client.send_text_message(options).await {
            Ok(message) => {
                let events = self
                    .apply_td_update_and_emit(homies_tdlib::TdUpdate::NewMessage(message.clone()))
                    .await;
                if let Some(ev) = events
                    .into_iter()
                    .find(|e| matches!(e, CoreEvent::MessagesUpdated { .. }))
                {
                    Ok(ev)
                } else {
                    Ok(self.emit_ack(
                        "send_text",
                        json!({ "chat_id": chat_id, "message_id": message.id }),
                    ))
                }
            }
            Err(err) => {
                if err.is_bot_topic_wrong_home() {
                    let reason = {
                        let mut state = self.state.write().await;
                        state
                            .topics
                            .handle_bot_topic_error(chat_id, &err)
                            .unwrap_or_else(|| err.to_string())
                    };
                    let degraded = CoreEvent::BotTopicDegraded { chat_id, reason };
                    self.emit(degraded.clone());
                    return Ok(degraded);
                }
                Err(self.fail_telegram(Some(chat_id), err).await)
            }
        }
    }

    pub(crate) async fn handle_edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: String,
        entities: Vec<TextEntity>,
    ) -> CoreResult<CoreEvent> {
        let formatted = FormattedText { text, entities };
        let edited = match self
            .td_client
            .edit_message_text(chat_id, message_id, &formatted)
            .await
        {
            Ok(msg) => msg,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        let events = self
            .apply_td_update_and_emit(homies_tdlib::TdUpdate::MessageContent {
                chat_id,
                message_id: edited.id,
                new_content: edited.content.clone(),
            })
            .await;
        if let Some(ev) = events.into_iter().next() {
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "edit_message",
                json!({ "chat_id": chat_id, "message_id": edited.id }),
            ))
        }
    }

    pub(crate) async fn handle_delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        revoke: bool,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .delete_messages(chat_id, &message_ids, revoke)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let _ = self
            .apply_td_update_and_emit(homies_tdlib::TdUpdate::DeleteMessages {
                chat_id,
                message_ids: message_ids.clone(),
                is_permanent: revoke,
                from_cache: false,
            })
            .await;
        Ok(self.emit_ack(
            "delete_messages",
            json!({ "chat_id": chat_id, "deleted_ids": message_ids }),
        ))
    }

    pub(crate) async fn handle_forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        send_copy: bool,
        remove_caption: bool,
    ) -> CoreResult<CoreEvent> {
        let forwarded = match self
            .td_client
            .forward_messages(chat_id, from_chat_id, &message_ids, send_copy, remove_caption)
            .await
        {
            Ok(msgs) => msgs,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        for msg in &forwarded {
            let _ = self
                .apply_td_update_and_emit(homies_tdlib::TdUpdate::NewMessage(msg.clone()))
                .await;
        }
        Ok(self.emit_ack(
            "forward_messages",
            json!({ "chat_id": chat_id, "count": forwarded.len() }),
        ))
    }

    pub(crate) async fn handle_pin_message(
        &self,
        chat_id: i64,
        message_id: i64,
        pin: bool,
        disable_notification: bool,
        only_for_self: bool,
    ) -> CoreResult<CoreEvent> {
        let res = if pin {
            self.td_client
                .pin_chat_message(chat_id, message_id, disable_notification, only_for_self)
                .await
        } else {
            self.td_client.unpin_chat_message(chat_id, message_id).await
        };
        if let Err(err) = res {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        Ok(self.emit_ack(
            "pin_message",
            json!({ "chat_id": chat_id, "message_id": message_id, "pinned": pin }),
        ))
    }

    pub(crate) async fn handle_toggle_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
        is_big: bool,
    ) -> CoreResult<CoreEvent> {
        let res = if add {
            self.td_client
                .add_message_reaction(chat_id, message_id, &emoji, is_big)
                .await
        } else {
            self.td_client
                .remove_message_reaction(chat_id, message_id, &emoji)
                .await
        };
        if let Err(err) = res {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        Ok(self.emit_ack(
            "toggle_reaction",
            json!({ "chat_id": chat_id, "message_id": message_id, "emoji": emoji, "added": add }),
        ))
    }

    pub(crate) async fn handle_vote_poll(
        &self,
        chat_id: i64,
        message_id: i64,
        option_ids: Vec<i32>,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .set_poll_answer(chat_id, message_id, &option_ids)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        Ok(self.emit_ack(
            "vote_poll",
            json!({ "chat_id": chat_id, "message_id": message_id, "option_ids": option_ids }),
        ))
    }

    pub(crate) async fn handle_click_inline_button(
        &self,
        chat_id: i64,
        message_id: i64,
        payload_base64: String,
    ) -> CoreResult<CoreEvent> {
        let answer = match self
            .td_client
            .get_callback_query_answer(chat_id, message_id, &payload_base64)
            .await
        {
            Ok(ans) => ans,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        Ok(self.emit_ack("click_inline_button", serde_json::to_value(answer)?))
    }

    pub(crate) async fn handle_search_chats(
        &self,
        query: String,
        limit: i32,
    ) -> CoreResult<CoreEvent> {
        let chat_ids = match self.td_client.search_chats(&query, limit).await {
            Ok(ids) => ids,
            Err(err) => return Err(self.fail_telegram(None, err).await),
        };
        Ok(self.emit_ack("search_chats", json!({ "query": query, "chat_ids": chat_ids })))
    }

    pub(crate) async fn handle_search_messages(
        &self,
        chat_id: i64,
        query: String,
        from_message_id: i64,
        offset: i32,
        limit: i32,
        message_thread_id: i64,
    ) -> CoreResult<CoreEvent> {
        let messages = match self
            .td_client
            .search_chat_messages(
                chat_id,
                &query,
                from_message_id,
                offset,
                limit,
                message_thread_id,
            )
            .await
        {
            Ok(msgs) => msgs,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        Ok(self.emit_ack(
            "search_messages",
            json!({ "chat_id": chat_id, "query": query, "messages": messages }),
        ))
    }
}
