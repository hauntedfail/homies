//! Single-reducer [`AppState`] unifying Plane A (Telegram TDLib) and Plane B (Hermes WS).

use std::collections::BTreeMap;

use homies_hermes::GatewayEvent;
use homies_security::NetworkPolicy;
use homies_tdlib::{
    AuthorizationState, Chat, ChatFolderInfo, ChatList, ChatType, ConnectionState, Message,
    SecretChat, SponsoredMessage,
};

use crate::drafts::DraftCoalescer;
use crate::dto::{
    AccountView, AppStateSnapshot, ChatSummary, CoreEvent, DualPlaneHealth, MediaFileView,
    SecretChatFingerprint, SponsoredMessageView,
};
use crate::error::{CoreError, CoreResult};
use crate::state_hermes::AgentPlaneState;
use crate::state_tdlib::{summarize_chat, upsert_message_vec};
use crate::topics::TopicManager;

/// Maximum number of messages kept in the open-chat viewport window.
pub const MAX_VIEWPORT_MESSAGES: usize = 100;

/// Internal account record held inside [`AppState`].
#[derive(Debug, Clone)]
pub struct AccountRecord {
    pub id: String,
    pub display_name: String,
    pub phone_hint: Option<String>,
    pub auth_state: AuthorizationState,
    pub connection_state: ConnectionState,
}

/// Internal chat record pairing TDLib `Chat` metadata with latest message and draft text.
#[derive(Debug, Clone)]
pub struct ChatRecord {
    pub chat: Chat,
    pub last_message: Option<Message>,
    pub draft_text: Option<String>,
}

/// Single-reducer domain state for `homies-core`.
#[derive(Debug, Clone)]
pub struct AppState {
    pub locked: bool,
    pub accounts: BTreeMap<String, AccountRecord>,
    pub active_account_id: Option<String>,
    pub selected_chat_list: ChatList,
    pub folders: Vec<ChatFolderInfo>,
    pub chats: BTreeMap<i64, ChatRecord>,
    pub open_chat_id: Option<i64>,
    pub open_chat_messages: Vec<Message>,
    pub open_chat_has_more: bool,
    pub open_chat_oldest_message_id: Option<i64>,
    pub secret_chats: BTreeMap<i32, SecretChat>,
    pub secret_fingerprints: BTreeMap<i32, SecretChatFingerprint>,
    pub topics: TopicManager,
    pub sponsored_messages: BTreeMap<i64, Vec<SponsoredMessageView>>,
    pub drafts: DraftCoalescer,
    pub media_files: BTreeMap<i32, MediaFileView>,
    pub agent_plane: AgentPlaneState,
    pub telegram_last_error: Option<String>,
    pub network_policy: NetworkPolicy,
    pub salvaged_from_corruption: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Creates a fresh default domain state.
    pub fn new() -> Self {
        Self {
            locked: false,
            accounts: BTreeMap::new(),
            active_account_id: None,
            selected_chat_list: ChatList::Main,
            folders: Vec::new(),
            chats: BTreeMap::new(),
            open_chat_id: None,
            open_chat_messages: Vec::new(),
            open_chat_has_more: false,
            open_chat_oldest_message_id: None,
            secret_chats: BTreeMap::new(),
            secret_fingerprints: BTreeMap::new(),
            topics: TopicManager::new(),
            sponsored_messages: BTreeMap::new(),
            drafts: DraftCoalescer::new(),
            media_files: BTreeMap::new(),
            agent_plane: AgentPlaneState::new(),
            telegram_last_error: None,
            network_policy: NetworkPolicy::default(),
            salvaged_from_corruption: false,
        }
    }

    /// Registers or updates an account and activates it if no account is currently active.
    pub fn upsert_account(
        &mut self,
        id: String,
        display_name: String,
        phone_hint: Option<String>,
    ) -> AccountView {
        let entry = self
            .accounts
            .entry(id.clone())
            .or_insert_with(|| AccountRecord {
                id: id.clone(),
                display_name: display_name.clone(),
                phone_hint: phone_hint.clone(),
                auth_state: AuthorizationState::WaitTdlibParameters,
                connection_state: ConnectionState::WaitingForNetwork,
            });
        entry.display_name = display_name;
        entry.phone_hint = phone_hint;
        if self.active_account_id.is_none() {
            self.active_account_id = Some(id.clone());
        }
        let is_active = self.active_account_id.as_deref() == Some(entry.id.as_str());
        AccountView {
            id: entry.id.clone(),
            display_name: entry.display_name.clone(),
            phone_hint: entry.phone_hint.clone(),
            auth_state: entry.auth_state.clone(),
            connection_state: entry.connection_state,
            is_active,
        }
    }

    /// Switches the active account and resets per-account chat viewport caches.
    pub fn switch_account(&mut self, account_id: &str) -> CoreResult<CoreEvent> {
        if !self.accounts.contains_key(account_id) {
            return Err(CoreError::NotFound(format!(
                "account '{account_id}' is not registered"
            )));
        }
        self.active_account_id = Some(account_id.to_string());
        self.chats.clear();
        self.open_chat_id = None;
        self.open_chat_messages.clear();
        self.open_chat_has_more = false;
        self.open_chat_oldest_message_id = None;
        Ok(CoreEvent::AccountSwitched {
            account_id: account_id.to_string(),
        })
    }

    /// Inserts or updates a TDLib `Chat` and returns its flattened [`ChatSummary`].
    pub fn upsert_chat(&mut self, chat: Chat) -> ChatSummary {
        let id = chat.id;
        let record = self.chats.entry(id).or_insert_with(|| ChatRecord {
            chat: chat.clone(),
            last_message: None,
            draft_text: None,
        });
        record.chat = chat;
        summarize_chat(record)
    }

    /// Hydrates a persisted [`ChatSummary`] (loaded from encrypted `LocalIndexStore`) into state.
    pub fn hydrate_chat_summary(&mut self, summary: ChatSummary) {
        let chat = Chat {
            id: summary.id,
            chat_type: summary.chat_type,
            title: summary.title,
            unread_count: summary.unread_count,
            last_read_inbox_message_id: 0,
            last_read_outbox_message_id: 0,
            message_auto_delete_time: summary.message_auto_delete_time,
            is_pinned: summary.is_pinned,
            mute_for: summary.mute_for,
            positions: summary.positions,
            view_as_topics: summary.view_as_topics,
        };
        self.chats.insert(
            chat.id,
            ChatRecord {
                chat,
                last_message: None,
                draft_text: summary.draft_text,
            },
        );
    }

    /// Replaces or merges messages for `open_chat_id`, enforcing `MAX_VIEWPORT_MESSAGES` (`100`).
    pub fn set_open_chat_window(
        &mut self,
        chat_id: i64,
        incoming: Vec<Message>,
        append_older: bool,
    ) -> CoreEvent {
        let switching = self.open_chat_id != Some(chat_id);
        self.open_chat_id = Some(chat_id);
        if switching || !append_older {
            self.open_chat_messages.clear();
            self.open_chat_has_more = false;
        }

        for msg in incoming {
            upsert_message_vec(&mut self.open_chat_messages, msg);
        }
        self.open_chat_messages.sort_by_key(|m| m.id);

        if self.open_chat_messages.len() > MAX_VIEWPORT_MESSAGES {
            let overflow = self.open_chat_messages.len() - MAX_VIEWPORT_MESSAGES;
            if append_older {
                self.open_chat_messages.truncate(MAX_VIEWPORT_MESSAGES);
            } else {
                self.open_chat_messages.drain(0..overflow);
            }
            self.open_chat_has_more = true;
        } else if self.open_chat_messages.len() == MAX_VIEWPORT_MESSAGES {
            self.open_chat_has_more = true;
        }

        self.open_chat_oldest_message_id = self.open_chat_messages.first().map(|m| m.id);
        self.messages_updated_event(chat_id)
    }

    /// Stores unmodified official Channel Sponsored Messages for `chat_id` (ToS 3.3).
    pub fn set_sponsored_messages(
        &mut self,
        chat_id: i64,
        messages: Vec<SponsoredMessage>,
    ) -> Vec<SponsoredMessageView> {
        let views: Vec<SponsoredMessageView> = messages
            .into_iter()
            .map(|message| SponsoredMessageView {
                chat_id,
                message,
                viewed: false,
            })
            .collect();
        self.sponsored_messages.insert(chat_id, views.clone());
        views
    }

    /// Marks an unmodified Channel Sponsored Message as viewed/clicked.
    pub fn mark_sponsored_viewed(&mut self, chat_id: i64, message_id: i64) {
        if let Some(list) = self.sponsored_messages.get_mut(&chat_id) {
            for item in list {
                if item.message.message_id == message_id {
                    item.viewed = true;
                }
            }
        }
    }

    /// Finds the owning chat ID for a given `secret_chat_id`, if loaded.
    pub fn find_chat_id_for_secret_chat(&self, secret_chat_id: i32) -> Option<i64> {
        self.chats.values().find_map(|rec| match rec.chat.chat_type {
            ChatType::Secret {
                secret_chat_id: sid,
                ..
            } if sid == secret_chat_id => Some(rec.chat.id),
            _ => None,
        })
    }

    /// Records an isolated Plane A Telegram error without disturbing Plane B Hermes sessions.
    pub fn record_telegram_error(
        &mut self,
        chat_id: Option<i64>,
        message: impl Into<String>,
    ) -> CoreEvent {
        let message = message.into();
        self.telegram_last_error = Some(message.clone());
        CoreEvent::TelegramError { chat_id, message }
    }

    /// Pure reducer applying a Plane B [`GatewayEvent`] strictly within [`AgentPlaneState`].
    pub fn apply_hermes_event(&mut self, agent_id: &str, event: GatewayEvent) -> Vec<CoreEvent> {
        self.agent_plane.apply_hermes_event(agent_id, event)
    }

    /// Produces a complete immutable [`AppStateSnapshot`] for UI rendering.
    pub fn snapshot(&self) -> AppStateSnapshot {
        let active_ref = self.active_account_id.as_deref();
        let accounts: Vec<AccountView> = self
            .accounts
            .values()
            .map(|a| AccountView {
                id: a.id.clone(),
                display_name: a.display_name.clone(),
                phone_hint: a.phone_hint.clone(),
                auth_state: a.auth_state.clone(),
                connection_state: a.connection_state,
                is_active: active_ref == Some(a.id.as_str()),
            })
            .collect();

        let telegram_state = active_ref
            .and_then(|id| self.accounts.get(id))
            .map(|a| a.connection_state)
            .unwrap_or(ConnectionState::WaitingForNetwork);

        let health = DualPlaneHealth {
            telegram_connected: telegram_state == ConnectionState::Ready,
            telegram_state,
            telegram_last_error: self.telegram_last_error.clone(),
            hermes_connected_agents: self.agent_plane.connected_count(),
            hermes_total_agents: self.agent_plane.total_count(),
            hermes_last_error: self.agent_plane.last_error().map(str::to_string),
            kill_switch_enabled: self.network_policy.kill_switch_enabled,
            proxy_active: self.network_policy.active_proxy().is_some(),
        };

        let mut chats: Vec<ChatSummary> = self.chats.values().map(summarize_chat).collect();
        chats.sort_by(|a, b| {
            b.is_pinned
                .cmp(&a.is_pinned)
                .then_with(|| b.last_message_date.cmp(&a.last_message_date))
                .then_with(|| a.id.cmp(&b.id))
        });

        AppStateSnapshot {
            locked: self.locked,
            active_account_id: self.active_account_id.clone(),
            accounts,
            selected_chat_list: self.selected_chat_list,
            folders: self.folders.clone(),
            chats,
            open_chat_id: self.open_chat_id,
            open_chat_messages: self.open_chat_messages.clone(),
            open_chat_has_more: self.open_chat_has_more,
            open_chat_oldest_message_id: self.open_chat_oldest_message_id,
            secret_chats: self.secret_chats.values().cloned().collect(),
            secret_fingerprints: self.secret_fingerprints.clone(),
            topics: self.topics.all_topics(),
            degraded_bot_chats: self.topics.degraded_chats(),
            sponsored_messages: self.sponsored_messages.clone(),
            draft_streams: self.drafts.all_views(),
            media_files: self.media_files.clone(),
            agents: self.agent_plane.views(),
            health,
            salvaged_from_corruption: self.salvaged_from_corruption,
        }
    }
}
