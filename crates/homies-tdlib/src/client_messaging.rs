//! High-level messaging, reactions, polls, inline callbacks, search, and file
//! transfer methods on [`TdClient`].

use serde_json::{json, Value};

use crate::client::{parse_message_list, CallbackQueryAnswer, SendTextOptions, TdClient};
use crate::error::TdError;
use crate::transport::TdTransport;
use crate::types::{FileInfo, FormattedText, Message};

impl<T: TdTransport> TdClient<T> {
    /// Sends a formatted text message with optional reply, quote, forum thread,
    /// and scheduled delivery date (`sendMessage`).
    ///
    /// Automatically promotes `BOT_TOPIC_WRONG_HOME` responses into
    /// [`TdError::BotTopicWrongHome`].
    pub async fn send_text_message(&self, options: SendTextOptions) -> Result<Message, TdError> {
        let reply_to = options.reply_to_message_id.map(|message_id| {
            let quote = options.quote_text.as_ref().map(|q| {
                json!({
                    "@type": "inputTextQuote",
                    "text": q.to_tdlib_json(),
                    "position": 0,
                })
            });
            json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": message_id,
                "quote": quote,
            })
        });

        let scheduling_state = options.schedule_date.map(|send_date| {
            json!({
                "@type": "messageSchedulingStateSendAtDate",
                "send_date": send_date,
            })
        });

        let resp = self
            .call(
                json!({
                    "@type": "sendMessage",
                    "chat_id": options.chat_id,
                    "message_thread_id": options.message_thread_id,
                    "reply_to": reply_to,
                    "options": {
                        "@type": "messageSendOptions",
                        "disable_notification": options.disable_notification,
                        "scheduling_state": scheduling_state,
                    },
                    "input_message_content": {
                        "@type": "inputMessageText",
                        "text": options.text.to_tdlib_json(),
                    },
                }),
                Some(options.chat_id),
            )
            .await?;

        Message::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib sendMessage response did not contain a valid message".to_string(),
        })
    }

    /// Edits the text content of an existing message (`editMessageText`).
    pub async fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &FormattedText,
    ) -> Result<Message, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "editMessageText",
                    "chat_id": chat_id,
                    "message_id": message_id,
                    "input_message_content": {
                        "@type": "inputMessageText",
                        "text": text.to_tdlib_json(),
                    },
                }),
                Some(chat_id),
            )
            .await?;
        Message::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib editMessageText response did not contain a valid message".to_string(),
        })
    }

    /// Deletes one or more messages from `chat_id` (`deleteMessages`).
    pub async fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: &[i64],
        revoke: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "deleteMessages",
                "chat_id": chat_id,
                "message_ids": message_ids,
                "revoke": revoke,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Forwards one or more messages from `from_chat_id` into `chat_id` (`forwardMessages`).
    pub async fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: &[i64],
        send_copy: bool,
        remove_caption: bool,
    ) -> Result<Vec<Message>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "forwardMessages",
                    "chat_id": chat_id,
                    "from_chat_id": from_chat_id,
                    "message_ids": message_ids,
                    "send_copy": send_copy,
                    "remove_caption": remove_caption,
                }),
                Some(chat_id),
            )
            .await?;
        Ok(parse_message_list(&resp))
    }

    /// Pins a message in `chat_id` (`pinChatMessage`).
    pub async fn pin_chat_message(
        &self,
        chat_id: i64,
        message_id: i64,
        disable_notification: bool,
        only_for_self: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "pinChatMessage",
                "chat_id": chat_id,
                "message_id": message_id,
                "disable_notification": disable_notification,
                "only_for_self": only_for_self,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Unpins a message in `chat_id` (`unpinChatMessage`).
    pub async fn unpin_chat_message(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "unpinChatMessage",
                "chat_id": chat_id,
                "message_id": message_id,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Adds an emoji reaction to a message (`addMessageReaction`).
    pub async fn add_message_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: &str,
        is_big: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "addMessageReaction",
                "chat_id": chat_id,
                "message_id": message_id,
                "reaction_type": {
                    "@type": "reactionTypeEmoji",
                    "emoji": emoji,
                },
                "is_big": is_big,
                "update_recent_reactions": true,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Removes an emoji reaction from a message (`removeMessageReaction`).
    pub async fn remove_message_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: &str,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "removeMessageReaction",
                "chat_id": chat_id,
                "message_id": message_id,
                "reaction_type": {
                    "@type": "reactionTypeEmoji",
                    "emoji": emoji,
                },
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Submits selected poll option indices (`setPollAnswer`).
    pub async fn set_poll_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        option_ids: &[i32],
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "setPollAnswer",
                "chat_id": chat_id,
                "message_id": message_id,
                "option_ids": option_ids,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Invokes an inline keyboard callback button (`getCallbackQueryAnswer`).
    pub async fn get_callback_query_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        payload_base64: &str,
    ) -> Result<CallbackQueryAnswer, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "getCallbackQueryAnswer",
                    "chat_id": chat_id,
                    "message_id": message_id,
                    "payload": {
                        "@type": "callbackQueryPayloadData",
                        "data": payload_base64,
                    },
                }),
                Some(chat_id),
            )
            .await?;
        Ok(CallbackQueryAnswer {
            text: resp
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            show_alert: resp
                .get("show_alert")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            url: resp
                .get("url")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        })
    }

    /// Searches local known chats by title or username (`searchChats`).
    pub async fn search_chats(&self, query: &str, limit: i32) -> Result<Vec<i64>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "searchChats",
                    "query": query,
                    "limit": limit,
                }),
                None,
            )
            .await?;
        let ids = resp
            .get("chat_ids")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default();
        Ok(ids)
    }

    /// Searches messages within a single chat or topic (`searchChatMessages`).
    pub async fn search_chat_messages(
        &self,
        chat_id: i64,
        query: &str,
        from_message_id: i64,
        offset: i32,
        limit: i32,
        message_thread_id: i64,
    ) -> Result<Vec<Message>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "searchChatMessages",
                    "chat_id": chat_id,
                    "query": query,
                    "from_message_id": from_message_id,
                    "offset": offset,
                    "limit": limit,
                    "message_thread_id": message_thread_id,
                }),
                Some(chat_id),
            )
            .await?;
        Ok(parse_message_list(&resp))
    }

    /// Initiates or resumes downloading a TDLib file (`downloadFile`).
    pub async fn download_file(
        &self,
        file_id: i32,
        priority: i32,
        offset: i64,
        limit: i64,
        synchronous: bool,
    ) -> Result<FileInfo, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "downloadFile",
                    "file_id": file_id,
                    "priority": priority,
                    "offset": offset,
                    "limit": limit,
                    "synchronous": synchronous,
                }),
                None,
            )
            .await?;
        FileInfo::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib downloadFile response did not contain a valid file".to_string(),
        })
    }

    /// Cancels an active or pending file download (`cancelDownloadFile`).
    pub async fn cancel_download_file(
        &self,
        file_id: i32,
        only_if_pending: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "cancelDownloadFile",
                "file_id": file_id,
                "only_if_pending": only_if_pending,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Deletes TDLib's plaintext cached file after secure vault ingestion (`deleteFile`).
    pub async fn delete_file(&self, file_id: i32) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "deleteFile",
                "file_id": file_id,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Sends a local photo, video, or document message (`sendMessage` with `inputFileLocal`).
    pub async fn send_media_message(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        reply_to_message_id: Option<i64>,
        media_kind: &str,
        local_path: &str,
        caption: &FormattedText,
    ) -> Result<Message, TdError> {
        let reply_to = reply_to_message_id.map(|message_id| {
            json!({
                "@type": "inputMessageReplyToMessage",
                "message_id": message_id,
            })
        });
        let input_file = json!({
            "@type": "inputFileLocal",
            "path": local_path,
        });
        let input_message_content = match media_kind {
            "photo" => json!({
                "@type": "inputMessagePhoto",
                "photo": input_file,
                "caption": caption.to_tdlib_json(),
            }),
            "video" => json!({
                "@type": "inputMessageVideo",
                "video": input_file,
                "caption": caption.to_tdlib_json(),
            }),
            _ => json!({
                "@type": "inputMessageDocument",
                "document": input_file,
                "caption": caption.to_tdlib_json(),
            }),
        };

        let resp = self
            .call(
                json!({
                    "@type": "sendMessage",
                    "chat_id": chat_id,
                    "message_thread_id": message_thread_id,
                    "reply_to": reply_to,
                    "input_message_content": input_message_content,
                }),
                Some(chat_id),
            )
            .await?;

        Message::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib sendMessage media response did not contain a valid message".to_string(),
        })
    }
}
