//! Secret Chats, Forum & Bot Topics, and Channel Sponsored Messages methods on [`TdClient`].

use serde_json::{json, Value};

use crate::client::TdClient;
use crate::error::TdError;
use crate::transport::TdTransport;
use crate::types::{Chat, ForumTopicInfo, SecretChat, SponsoredMessage};

impl<T: TdTransport> TdClient<T> {
    // -------------------------------------------------------------------------
    // Secret Chats (End-to-End Encrypted)
    // -------------------------------------------------------------------------

    /// Starts a new End-to-End Encrypted Secret Chat with `user_id` (`createNewSecretChat`).
    pub async fn create_new_secret_chat(&self, user_id: i64) -> Result<Chat, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "createNewSecretChat",
                    "user_id": user_id,
                }),
                None,
            )
            .await?;
        Chat::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib createNewSecretChat response did not contain a valid chat".to_string(),
        })
    }

    /// Fetches Secret Chat state and key fingerprint metadata (`getSecretChat`).
    pub async fn get_secret_chat(&self, secret_chat_id: i32) -> Result<SecretChat, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "getSecretChat",
                    "secret_chat_id": secret_chat_id,
                }),
                None,
            )
            .await?;
        SecretChat::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib getSecretChat response did not contain a valid secretChat".to_string(),
        })
    }

    /// Permanently closes an active Secret Chat (`closeSecretChat`).
    pub async fn close_secret_chat(&self, secret_chat_id: i32) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "closeSecretChat",
                "secret_chat_id": secret_chat_id,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Sets per-chat auto-delete / Secret Chat self-destruct TTL (`setChatMessageAutoDeleteTime`).
    pub async fn set_chat_message_auto_delete_time(
        &self,
        chat_id: i64,
        ttl: i32,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "setChatMessageAutoDeleteTime",
                "chat_id": chat_id,
                "message_auto_delete_time": ttl,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Forum Topics & Bot Threaded Mode
    // -------------------------------------------------------------------------

    /// Lists forum or Bot Threaded Mode topics for `chat_id` (`getForumTopics`).
    pub async fn get_forum_topics(
        &self,
        chat_id: i64,
        query: &str,
        offset_date: i32,
        offset_message_id: i64,
        offset_message_thread_id: i64,
        limit: i32,
    ) -> Result<Vec<ForumTopicInfo>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "getForumTopics",
                    "chat_id": chat_id,
                    "query": query,
                    "offset_date": offset_date,
                    "offset_message_id": offset_message_id,
                    "offset_message_thread_id": offset_message_thread_id,
                    "limit": limit,
                }),
                Some(chat_id),
            )
            .await?;
        let topics = resp
            .get("topics")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(ForumTopicInfo::from_json).collect())
            .unwrap_or_default();
        Ok(topics)
    }

    /// Creates a new forum or Bot Threaded Mode topic (`createForumTopic`).
    ///
    /// Automatically maps server-side `BOT_TOPIC_WRONG_HOME` responses into
    /// [`TdError::BotTopicWrongHome`] for clean caller recovery.
    pub async fn create_forum_topic(
        &self,
        chat_id: i64,
        name: &str,
        icon_custom_emoji_id: Option<i64>,
    ) -> Result<ForumTopicInfo, TdError> {
        let icon = json!({
            "@type": "forumTopicIcon",
            "color": 0,
            "custom_emoji_id": icon_custom_emoji_id.unwrap_or(0).to_string(),
        });
        let resp = self
            .call(
                json!({
                    "@type": "createForumTopic",
                    "chat_id": chat_id,
                    "name": name,
                    "icon": icon,
                }),
                Some(chat_id),
            )
            .await?;
        ForumTopicInfo::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib createForumTopic response did not contain forumTopicInfo".to_string(),
        })
    }

    /// Edits the title and optional custom emoji icon of a forum topic (`editForumTopic`).
    pub async fn edit_forum_topic(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        name: &str,
        edit_icon_custom_emoji: bool,
        icon_custom_emoji_id: Option<i64>,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "editForumTopic",
                "chat_id": chat_id,
                "message_thread_id": message_thread_id,
                "name": name,
                "edit_icon_custom_emoji": edit_icon_custom_emoji,
                "icon_custom_emoji_id": icon_custom_emoji_id.unwrap_or(0).to_string(),
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Opens or closes a forum topic (`toggleForumTopicIsClosed`).
    pub async fn toggle_forum_topic_is_closed(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        is_closed: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "toggleForumTopicIsClosed",
                "chat_id": chat_id,
                "message_thread_id": message_thread_id,
                "is_closed": is_closed,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Deletes a forum topic and its messages (`deleteForumTopic`).
    pub async fn delete_forum_topic(
        &self,
        chat_id: i64,
        message_thread_id: i64,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "deleteForumTopic",
                "chat_id": chat_id,
                "message_thread_id": message_thread_id,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Channels & Official Sponsored Messages (Telegram API ToS 3.3)
    // -------------------------------------------------------------------------

    /// Retrieves official Sponsored Messages for a broadcast channel (`getChatSponsoredMessages`).
    pub async fn get_chat_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<SponsoredMessage>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "getChatSponsoredMessages",
                    "chat_id": chat_id,
                }),
                Some(chat_id),
            )
            .await?;
        let messages = resp
            .get("messages")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(SponsoredMessage::from_json)
                    .collect()
            })
            .unwrap_or_default();
        Ok(messages)
    }

    /// Reports a user click on an official Channel Sponsored Message (`clickChatSponsoredMessage`).
    pub async fn click_chat_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
        from_fullscreen: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "clickChatSponsoredMessage",
                "chat_id": chat_id,
                "message_id": message_id,
                "is_media_click": is_media_click,
                "from_fullscreen": from_fullscreen,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }
}
