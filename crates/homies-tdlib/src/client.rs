//! High-level typed async TDLib client covering auth, chats, Secret Chats,
//! Forum & Bot Topics, and Channel Sponsored Messages.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::broadcast;

use crate::error::TdError;
use crate::privacy::{build_privacy_startup_requests, PrivacyStartupConfig, TdProxyRequest};
use crate::transport::TdTransport;
use crate::types::{
    Chat, ChatList, ChatNotificationSettings, DraftMessage, FormattedText, Message, TdUpdate,
    TdlibParameters,
};

/// Parameters for [`TdClient::send_text_message`], supporting replies, quotes,
/// forum/bot threads, and scheduled delivery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendTextOptions {
    /// Target chat identifier.
    pub chat_id: i64,
    /// Optional forum or Bot Threaded Mode topic identifier (`0` for unthreaded).
    #[serde(default)]
    pub message_thread_id: i64,
    /// Optional message identifier being replied to.
    #[serde(default)]
    pub reply_to_message_id: Option<i64>,
    /// Optional partial quote text attached to the reply.
    #[serde(default)]
    pub quote_text: Option<FormattedText>,
    /// Formatted message body.
    pub text: FormattedText,
    /// Optional Unix timestamp for scheduled delivery (`messageSchedulingStateSendAtDate`).
    #[serde(default)]
    pub schedule_date: Option<i32>,
    /// When true, sends the message silently without triggering peer notifications.
    #[serde(default)]
    pub disable_notification: bool,
}

impl SendTextOptions {
    /// Creates a minimal plain-text send request for `chat_id`.
    pub fn plain(chat_id: i64, text: impl Into<String>) -> Self {
        Self {
            chat_id,
            message_thread_id: 0,
            reply_to_message_id: None,
            quote_text: None,
            text: FormattedText::plain(text),
            schedule_date: None,
            disable_notification: false,
        }
    }
}

/// Response returned by [`TdClient::get_callback_query_answer`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallbackQueryAnswer {
    /// Toast or alert message returned by the bot.
    pub text: String,
    /// True if the client should display `text` as a modal alert instead of a toast.
    pub show_alert: bool,
    /// Optional URL returned by the bot.
    pub url: Option<String>,
}

/// Typed async TDLib 1.8.71 client parameterized over [`TdTransport`].
#[derive(Clone)]
pub struct TdClient<T: TdTransport> {
    transport: Arc<T>,
}

impl<T: TdTransport> TdClient<T> {
    /// Wraps a [`TdTransport`] instance in a new typed [`TdClient`].
    pub fn new(transport: T) -> Self {
        Self {
            transport: Arc::new(transport),
        }
    }

    /// Wraps an already shared [`Arc<T>`] transport in a new [`TdClient`].
    pub fn from_arc(transport: Arc<T>) -> Self {
        Self { transport }
    }

    /// Returns a reference to the underlying transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Subscribes to asynchronous [`TdUpdate`] events emitted by the transport.
    pub fn subscribe_updates(&self) -> broadcast::Receiver<TdUpdate> {
        self.transport.subscribe_updates()
    }

    /// Sends a raw TDLib request and checks the response for `@type = "error"`.
    pub(crate) async fn call(
        &self,
        request: Value,
        chat_id: Option<i64>,
    ) -> Result<Value, TdError> {
        let response = self.transport.send_raw(request).await?;
        TdError::check_response(&response, chat_id)?;
        Ok(response)
    }

    // -------------------------------------------------------------------------
    // Privacy Startup & Authentication
    // -------------------------------------------------------------------------

    /// Applies the mandatory zero-telemetry privacy options, optional pre-auth proxy,
    /// and optional network kill-switch BEFORE authentication begins.
    pub async fn apply_privacy_startup(
        &self,
        proxy: Option<&TdProxyRequest>,
        kill_switch: bool,
    ) -> Result<(), TdError> {
        for req in build_privacy_startup_requests(proxy, kill_switch) {
            self.call(req, None).await?;
        }
        Ok(())
    }

    /// Applies a custom [`PrivacyStartupConfig`] before authentication.
    pub async fn apply_privacy_config(&self, config: &PrivacyStartupConfig) -> Result<(), TdError> {
        for req in config.build_requests() {
            self.call(req, None).await?;
        }
        Ok(())
    }

    /// Sends `setTdlibParameters` to initialize the encrypted local TDLib database.
    pub async fn set_tdlib_parameters(&self, params: &TdlibParameters) -> Result<(), TdError> {
        self.call(params.to_tdlib_json(), None).await?;
        Ok(())
    }

    /// Initiates QR code login (`requestQrCodeAuthentication`).
    pub async fn request_qr_code_authentication(
        &self,
        other_user_ids: &[i64],
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "requestQrCodeAuthentication",
                "other_user_ids": other_user_ids,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Submits a phone number for authentication (`setAuthenticationPhoneNumber`).
    pub async fn set_authentication_phone_number(&self, phone_number: &str) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "setAuthenticationPhoneNumber",
                "phone_number": phone_number,
                "settings": {
                    "@type": "phoneNumberAuthenticationSettings",
                    "allow_flash_call": false,
                    "allow_missed_call": false,
                    "is_current_phone_number": false,
                    "has_unknown_phone_number": false,
                    "allow_sms_retriever_api": false,
                }
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Verifies the login code (`checkAuthenticationCode`).
    pub async fn check_authentication_code(&self, code: &str) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "checkAuthenticationCode",
                "code": code,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Verifies the account's two-step cloud password (`checkAuthenticationPassword`).
    pub async fn check_authentication_password(&self, password: &str) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "checkAuthenticationPassword",
                "password": password,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Terminates the active Telegram session (`logOut`).
    pub async fn log_out(&self) -> Result<(), TdError> {
        self.call(json!({ "@type": "logOut" }), None).await?;
        Ok(())
    }

    // -------------------------------------------------------------------------
    // Chat List, History, Drafts & Preferences
    // -------------------------------------------------------------------------

    /// Requests the next batch of chats for `chat_list` (`loadChats`).
    pub async fn load_chats(&self, chat_list: ChatList, limit: i32) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "loadChats",
                "chat_list": chat_list.to_tdlib_json(),
                "limit": limit,
            }),
            None,
        )
        .await?;
        Ok(())
    }

    /// Fetches metadata for a single chat (`getChat`).
    pub async fn get_chat(&self, chat_id: i64) -> Result<Chat, TdError> {
        let resp = self
            .call(
                json!({ "@type": "getChat", "chat_id": chat_id }),
                Some(chat_id),
            )
            .await?;
        Chat::from_json(&resp).ok_or_else(|| TdError::ApiError {
            code: 500,
            message: "TDLib getChat response did not contain a valid chat object".to_string(),
        })
    }

    /// Fetches a bounded page of chat history (`getChatHistory`).
    pub async fn get_chat_history(
        &self,
        chat_id: i64,
        from_message_id: i64,
        offset: i32,
        limit: i32,
        only_local: bool,
    ) -> Result<Vec<Message>, TdError> {
        let resp = self
            .call(
                json!({
                    "@type": "getChatHistory",
                    "chat_id": chat_id,
                    "from_message_id": from_message_id,
                    "offset": offset,
                    "limit": limit,
                    "only_local": only_local,
                }),
                Some(chat_id),
            )
            .await?;
        Ok(parse_message_list(&resp))
    }

    /// Notifies TDLib that the user opened `chat_id` (`openChat`).
    pub async fn open_chat(&self, chat_id: i64) -> Result<(), TdError> {
        self.call(
            json!({ "@type": "openChat", "chat_id": chat_id }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Notifies TDLib that the user closed `chat_id` (`closeChat`).
    pub async fn close_chat(&self, chat_id: i64) -> Result<(), TdError> {
        self.call(
            json!({ "@type": "closeChat", "chat_id": chat_id }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Reports genuinely viewed messages (`viewMessages`).
    pub async fn view_messages(
        &self,
        chat_id: i64,
        message_ids: &[i64],
        force_read: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "viewMessages",
                "chat_id": chat_id,
                "message_ids": message_ids,
                "force_read": force_read,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Updates or clears the cloud-synced draft in `chat_id` (`setChatDraftMessage`).
    pub async fn set_chat_draft_message(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        draft: Option<&DraftMessage>,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "setChatDraftMessage",
                "chat_id": chat_id,
                "message_thread_id": message_thread_id,
                "draft_message": draft.map(DraftMessage::to_tdlib_json),
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Pins or unpins `chat_id` inside `chat_list` (`toggleChatIsPinned`).
    pub async fn toggle_chat_is_pinned(
        &self,
        chat_list: ChatList,
        chat_id: i64,
        is_pinned: bool,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "toggleChatIsPinned",
                "chat_list": chat_list.to_tdlib_json(),
                "chat_id": chat_id,
                "is_pinned": is_pinned,
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Updates notification mute settings for `chat_id` (`setChatNotificationSettings`).
    pub async fn set_chat_notification_settings(
        &self,
        chat_id: i64,
        settings: &ChatNotificationSettings,
    ) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "setChatNotificationSettings",
                "chat_id": chat_id,
                "notification_settings": settings.to_tdlib_json(),
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }

    /// Adds `chat_id` to `chat_list` (Archive or custom folder) (`addChatToList`).
    pub async fn add_chat_to_list(&self, chat_id: i64, chat_list: ChatList) -> Result<(), TdError> {
        self.call(
            json!({
                "@type": "addChatToList",
                "chat_id": chat_id,
                "chat_list": chat_list.to_tdlib_json(),
            }),
            Some(chat_id),
        )
        .await?;
        Ok(())
    }
}

pub(crate) fn parse_message_list(resp: &Value) -> Vec<Message> {
    resp.get("messages")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(Message::from_json).collect())
        .unwrap_or_default()
}
