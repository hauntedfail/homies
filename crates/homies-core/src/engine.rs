//! Core UI-agnostic domain engine coordinating Plane A (TDLib), Plane B (Hermes WS),
//! encrypted `LocalIndexStore`, `KeyStore`, and `SecretMediaGuard`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use homies_hermes::{FleetRegistry, GatewayClient, GatewayConnection};
use homies_security::{wrap_master_key, DerivedWrap, KeyStore, MasterKey, MediaVault};
use homies_tdlib::{TdClient, TdError, TdTransport, TdUpdate};
use serde_json::{json, Value};
use tokio::sync::{broadcast, Mutex as AsyncMutex, RwLock};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::dto::{AppStateSnapshot, CoreCommand, CoreEvent};
use crate::error::{CoreError, CoreResult};
use crate::secret_chat::SecretMediaGuard;
use crate::state::AppState;
use crate::store::LocalIndexStore;

const EVENT_CHANNEL_CAPACITY: usize = 512;

/// UI-agnostic dual-plane domain engine parameterized over [`TdTransport`].
pub struct HomiesEngine<T: TdTransport + 'static> {
    pub(crate) td_client: TdClient<T>,
    pub(crate) gateway_client: GatewayClient,
    pub(crate) fleet: Mutex<FleetRegistry>,
    pub(crate) connections: AsyncMutex<HashMap<String, GatewayConnection>>,
    pub(crate) hermes_tasks: AsyncMutex<HashMap<String, JoinHandle<()>>>,
    pub(crate) keystore: Arc<dyn KeyStore>,
    pub(crate) media_guard: Arc<SecretMediaGuard>,
    pub(crate) store: Mutex<LocalIndexStore>,
    pub(crate) state: Arc<RwLock<AppState>>,
    pub(crate) events_tx: broadcast::Sender<CoreEvent>,
    pub(crate) passcode_wrap: Mutex<Option<DerivedWrap>>,
    master_key: MasterKey,
    td_update_task: Mutex<Option<JoinHandle<()>>>,
}

impl<T: TdTransport + 'static> Drop for HomiesEngine<T> {
    fn drop(&mut self) {
        let _ = self.media_guard.wipe_all();
        if let Ok(mut guard) = self.td_update_task.lock() {
            if let Some(handle) = guard.take() {
                handle.abort();
            }
        }
        if let Ok(mut tasks) = self.hermes_tasks.try_lock() {
            for (_, handle) in tasks.drain() {
                handle.abort();
            }
        }
    }
}

impl<T: TdTransport + 'static> HomiesEngine<T> {
    /// Initializes a new [`HomiesEngine`], hydrating persisted accounts and Hermes endpoints
    /// from the encrypted [`LocalIndexStore`] and starting the background TDLib update pump.
    pub fn new(
        td_client: TdClient<T>,
        keystore: Arc<dyn KeyStore>,
        vault: MediaVault,
        store: LocalIndexStore,
        master_key: MasterKey,
    ) -> CoreResult<Self> {
        let gateway_client = GatewayClient::new()?;
        let (events_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);

        let mut initial_state = AppState::new();
        initial_state.salvaged_from_corruption = store.salvaged_from_corruption();

        for acc in store.load_accounts()? {
            initial_state.upsert_account(acc.id, acc.display_name, acc.phone_hint);
        }
        if let Some(active_id) = initial_state.active_account_id.clone() {
            for chat in store.load_chats(&active_id)? {
                initial_state.hydrate_chat_summary(chat);
            }
        }

        let mut fleet = FleetRegistry::new();
        for endpoint in store.load_agent_endpoints()? {
            fleet.upsert(endpoint.clone())?;
            initial_state.agent_plane.upsert_endpoint(&endpoint);
        }

        let salvaged_event = if store.salvaged_from_corruption() {
            Some(CoreEvent::IndexSalvaged {
                path: store.path().display().to_string(),
                reason: "SQLite local index rebuilt after PRAGMA quick_check failure".to_string(),
            })
        } else {
            None
        };

        let persisted_passcode_wrap = store.load_passcode_wrap()?;
        let state = Arc::new(RwLock::new(initial_state));
        let td_task = spawn_td_update_pump(&td_client, Arc::clone(&state), events_tx.clone());

        let engine = Self {
            td_client,
            gateway_client,
            fleet: Mutex::new(fleet),
            connections: AsyncMutex::new(HashMap::new()),
            hermes_tasks: AsyncMutex::new(HashMap::new()),
            keystore,
            media_guard: Arc::new(SecretMediaGuard::new(vault)),
            store: Mutex::new(store),
            state,
            events_tx,
            passcode_wrap: Mutex::new(persisted_passcode_wrap),
            master_key,
            td_update_task: Mutex::new(td_task),
        };

        if let Some(ev) = salvaged_event {
            engine.emit(ev);
        }
        Ok(engine)
    }

    /// Ensures the background TDLib update pump task is running on the active Tokio runtime.
    pub fn ensure_td_update_pump(&self) -> bool {
        let Ok(mut guard) = self.td_update_task.lock() else {
            return false;
        };
        if guard.is_some() {
            return true;
        }
        *guard = spawn_td_update_pump(
            &self.td_client,
            Arc::clone(&self.state),
            self.events_tx.clone(),
        );
        guard.is_some()
    }

    /// Configures and persists an Argon2id passcode wrap used by `LockApp` and `UnlockWithPasscode`.
    pub fn set_passcode(&self, passcode: &str) -> CoreResult<()> {
        let wrap = wrap_master_key(&self.master_key, passcode)?;
        {
            let store = self
                .store
                .lock()
                .map_err(|_| CoreError::InvalidCommand("local index mutex poisoned".into()))?;
            store.save_passcode_wrap(&wrap)?;
        }
        let mut guard = self
            .passcode_wrap
            .lock()
            .map_err(|_| CoreError::InvalidCommand("passcode wrap mutex poisoned".into()))?;
        *guard = Some(wrap);
        Ok(())
    }

    /// Subscribes to the broadcast stream of typed [`CoreEvent`] updates.
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events_tx.subscribe()
    }

    /// Returns a point-in-time immutable [`AppStateSnapshot`].
    pub async fn snapshot(&self) -> AppStateSnapshot {
        self.state.read().await.snapshot()
    }

    /// Returns a reference to the Secret Chat [`SecretMediaGuard`].
    pub fn media_guard(&self) -> &Arc<SecretMediaGuard> {
        &self.media_guard
    }

    /// Returns a reference to the underlying Plane A [`TdClient`].
    pub fn td_client(&self) -> &TdClient<T> {
        &self.td_client
    }

    /// Directly feeds a [`TdUpdate`] into the single reducer and broadcasts resulting events.
    pub async fn process_td_update(&self, update: TdUpdate) -> Vec<CoreEvent> {
        self.apply_td_update_and_emit(update).await
    }

    /// Dispatches any typed [`CoreCommand`] through the engine, isolating Plane A and Plane B.
    pub async fn dispatch(&self, cmd: CoreCommand) -> CoreResult<CoreEvent> {
        if self.state.read().await.locked
            && !matches!(
                cmd,
                CoreCommand::UnlockWithPasscode { .. } | CoreCommand::GetSnapshot
            )
        {
            return Err(CoreError::Locked(
                "unlock the application with your passcode first".to_string(),
            ));
        }

        match cmd {
            CoreCommand::AddAccount { account_id, display_name, phone_hint } => {
                self.handle_add_account(account_id, display_name, phone_hint).await
            }
            CoreCommand::SwitchAccount { account_id } => self.handle_switch_account(account_id).await,
            CoreCommand::RequestQrLogin { other_user_ids } => {
                if let Err(err) = self.td_client.request_qr_code_authentication(&other_user_ids).await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("request_qr_login", json!({ "status": "requested" })))
            }
            CoreCommand::SetAuthPhone { phone_number } => {
                if let Err(err) = self.td_client.set_authentication_phone_number(&phone_number).await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("set_auth_phone", json!({ "status": "submitted" })))
            }
            CoreCommand::SubmitAuthCode { code } => {
                if let Err(err) = self.td_client.check_authentication_code(&code).await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("submit_auth_code", json!({ "status": "verified" })))
            }
            CoreCommand::SubmitAuthPassword { password } => {
                if let Err(err) = self.td_client.check_authentication_password(&password).await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("submit_auth_password", json!({ "status": "verified" })))
            }
            CoreCommand::Logout => {
                let _ = self.media_guard.wipe_all()?;
                if let Err(err) = self.td_client.log_out().await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("logout", json!({ "status": "logged_out" })))
            }
            CoreCommand::SetPasscode { passcode } => {
                self.set_passcode(&passcode)?;
                Ok(self.emit_ack("set_passcode", json!({ "configured": true })))
            }
            CoreCommand::LockApp => {
                let _ = self.media_guard.wipe_all()?;
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.locked = true;
                    state.snapshot()
                };
                let ev = CoreEvent::StateUpdated { snapshot: Box::new(snapshot) };
                self.emit(ev.clone());
                Ok(ev)
            }
            CoreCommand::UnlockWithPasscode { passcode } => {
                self.handle_unlock_passcode(&passcode).await
            }
            CoreCommand::AddProxy { proxy } => self.handle_add_proxy(proxy).await,
            CoreCommand::SetKillSwitch { enabled } => self.handle_set_kill_switch(enabled).await,
            CoreCommand::ConfigurePrivacy { config } => self.handle_configure_privacy(config).await,
            CoreCommand::LoadChats { chat_list, limit } => {
                if let Err(err) = self.td_client.load_chats(chat_list, limit).await {
                    return Err(self.fail_telegram(None, err).await);
                }
                Ok(self.emit_ack("load_chats", json!({ "limit": limit })))
            }
            CoreCommand::OpenChat { chat_id } => self.handle_open_chat(chat_id).await,
            CoreCommand::LoadMoreHistory { chat_id, from_message_id, limit } => {
                self.handle_load_more_history(chat_id, from_message_id, limit).await
            }
            CoreCommand::SelectFolder { chat_list } => {
                let snapshot = {
                    let mut state = self.state.write().await;
                    state.selected_chat_list = chat_list;
                    state.snapshot()
                };
                let ev = CoreEvent::StateUpdated { snapshot: Box::new(snapshot) };
                self.emit(ev.clone());
                Ok(ev)
            }
            CoreCommand::TogglePinChat { chat_list, chat_id, is_pinned } => {
                self.handle_toggle_pin_chat(chat_list, chat_id, is_pinned).await
            }
            CoreCommand::ToggleArchiveChat { chat_id, archive } => {
                self.handle_toggle_archive_chat(chat_id, archive).await
            }
            CoreCommand::SetChatMute { chat_id, mute_for, use_default_mute_for } => {
                self.handle_set_chat_mute(chat_id, mute_for, use_default_mute_for).await
            }
            CoreCommand::SetChatDraft { chat_id, message_thread_id, text, reply_to_message_id } => {
                self.handle_set_chat_draft(chat_id, message_thread_id, text, reply_to_message_id).await
            }
            CoreCommand::CreateSecretChat { user_id } => self.handle_create_secret_chat(user_id).await,
            CoreCommand::CloseSecretChat { secret_chat_id, chat_id } => {
                self.handle_close_secret_chat(secret_chat_id, chat_id).await
            }
            CoreCommand::SetChatAutoDeleteTime { chat_id, ttl } => {
                self.handle_set_auto_delete(chat_id, ttl).await
            }
            CoreCommand::InspectSecretChatFingerprint { secret_chat_id } => {
                self.handle_inspect_secret_fingerprint(secret_chat_id).await
            }
            CoreCommand::IngestSecretMedia { chat_id, media_id, mime_type, plaintext_path, td_file_id } => {
                self.handle_ingest_secret_media(chat_id, media_id, mime_type, plaintext_path, td_file_id).await
            }
            CoreCommand::LoadForumTopics { chat_id, query, limit } => {
                self.handle_load_forum_topics(chat_id, query, limit).await
            }
            CoreCommand::CreateForumTopic { chat_id, name, icon_custom_emoji_id } => {
                self.handle_create_forum_topic(chat_id, name, icon_custom_emoji_id).await
            }
            CoreCommand::EditForumTopic { chat_id, message_thread_id, name, edit_icon_custom_emoji, icon_custom_emoji_id } => {
                self.handle_edit_forum_topic(chat_id, message_thread_id, name, edit_icon_custom_emoji, icon_custom_emoji_id).await
            }
            CoreCommand::ToggleTopicClosed { chat_id, message_thread_id, is_closed } => {
                self.handle_toggle_topic_closed(chat_id, message_thread_id, is_closed).await
            }
            CoreCommand::DeleteForumTopic { chat_id, message_thread_id } => {
                self.handle_delete_forum_topic(chat_id, message_thread_id).await
            }
            CoreCommand::LoadSponsoredMessages { chat_id } => {
                self.handle_load_sponsored_messages(chat_id).await
            }
            CoreCommand::ViewSponsoredMessage { chat_id, message_id, is_media_click, from_fullscreen } => {
                self.handle_view_sponsored_message(chat_id, message_id, is_media_click, from_fullscreen).await
            }
            CoreCommand::SendText { chat_id, text, entities, reply_to_message_id, quote_text, message_thread_id, schedule_date, disable_notification } => {
                self.handle_send_text(chat_id, text, entities, reply_to_message_id, quote_text, message_thread_id, schedule_date, disable_notification).await
            }
            CoreCommand::EditMessage { chat_id, message_id, text, entities } => {
                self.handle_edit_message(chat_id, message_id, text, entities).await
            }
            CoreCommand::DeleteMessages { chat_id, message_ids, revoke } => {
                self.handle_delete_messages(chat_id, message_ids, revoke).await
            }
            CoreCommand::ForwardMessages { chat_id, from_chat_id, message_ids, send_copy, remove_caption } => {
                self.handle_forward_messages(chat_id, from_chat_id, message_ids, send_copy, remove_caption).await
            }
            CoreCommand::PinMessage { chat_id, message_id, pin, disable_notification, only_for_self } => {
                self.handle_pin_message(chat_id, message_id, pin, disable_notification, only_for_self).await
            }
            CoreCommand::ToggleReaction { chat_id, message_id, emoji, add, is_big } => {
                self.handle_toggle_reaction(chat_id, message_id, emoji, add, is_big).await
            }
            CoreCommand::VotePoll { chat_id, message_id, option_ids } => {
                self.handle_vote_poll(chat_id, message_id, option_ids).await
            }
            CoreCommand::ClickInlineButton { chat_id, message_id, payload_base64 } => {
                self.handle_click_inline_button(chat_id, message_id, payload_base64).await
            }
            CoreCommand::SearchChats { query, limit } => self.handle_search_chats(query, limit).await,
            CoreCommand::SearchMessages { chat_id, query, from_message_id, offset, limit, message_thread_id } => {
                self.handle_search_messages(chat_id, query, from_message_id, offset, limit, message_thread_id).await
            }
            CoreCommand::DownloadMedia { chat_id, file_id, mime_type } => self.handle_download_media(chat_id, file_id, mime_type).await,
            CoreCommand::CancelMediaDownload { file_id } => self.handle_cancel_media_download(file_id).await,
            CoreCommand::SendMedia { chat_id, kind, local_path, caption, reply_to_message_id, message_thread_id } => self.handle_send_media(chat_id, kind, local_path, caption, reply_to_message_id, message_thread_id).await,
            CoreCommand::RegisterAgent { endpoint, session_token } => {
                self.handle_register_agent(endpoint, session_token).await
            }
            CoreCommand::RemoveAgent { agent_id } => self.handle_remove_agent(agent_id).await,
            CoreCommand::ConnectAgent { agent_id, session_token } => {
                self.handle_connect_agent(agent_id, session_token).await
            }
            CoreCommand::DisconnectAgent { agent_id } => self.handle_disconnect_agent(agent_id).await,
            CoreCommand::SendAgentMessage { agent_id, session_id, text } => {
                self.handle_send_agent_message(agent_id, session_id, text).await
            }
            CoreCommand::RespondAgentPrompt { agent_id, request_id, result } => {
                self.handle_respond_agent_prompt(agent_id, request_id, result).await
            }
            CoreCommand::ListAgentProfiles { agent_id } => self.handle_list_agent_profiles(agent_id).await,
            CoreCommand::LoadAgentTranscript { agent_id, session_id, cursor, limit } => {
                self.handle_load_agent_transcript(agent_id, session_id, cursor, limit).await
            }
            CoreCommand::ListSubagents { agent_id } => self.handle_list_subagents(agent_id).await,
            CoreCommand::TailSubagent { agent_id, subagent_id } => {
                self.handle_tail_subagent(agent_id, subagent_id).await
            }
            CoreCommand::SteerSubagent { agent_id, subagent_id, message } => {
                self.handle_steer_subagent(agent_id, subagent_id, message).await
            }
            CoreCommand::InterruptSubagent { agent_id, subagent_id } => {
                self.handle_interrupt_subagent(agent_id, subagent_id).await
            }
            CoreCommand::GetSnapshot => Ok(CoreEvent::StateUpdated {
                snapshot: Box::new(self.snapshot().await),
            }),
        }
    }

    pub(crate) fn emit(&self, event: CoreEvent) {
        let _ = self.events_tx.send(event);
    }

    pub(crate) fn emit_ack(&self, command: &str, detail: Value) -> CoreEvent {
        let event = CoreEvent::CommandAck {
            command: command.to_string(),
            correlation_id: Uuid::new_v4().to_string(),
            detail,
        };
        self.emit(event.clone());
        event
    }

    pub(crate) async fn apply_td_update_and_emit(&self, update: TdUpdate) -> Vec<CoreEvent> {
        let events = {
            let mut state = self.state.write().await;
            state.apply_td_update(update)
        };
        for ev in &events {
            self.emit(ev.clone());
        }
        events
    }

    pub(crate) async fn fail_telegram(&self, chat_id: Option<i64>, err: TdError) -> CoreError {
        let ev = {
            let mut state = self.state.write().await;
            state.record_telegram_error(chat_id, err.to_string())
        };
        self.emit(ev);
        CoreError::Tdlib(err)
    }
}

fn spawn_td_update_pump<T: TdTransport + 'static>(
    td_client: &TdClient<T>,
    state: Arc<RwLock<AppState>>,
    events_tx: broadcast::Sender<CoreEvent>,
) -> Option<JoinHandle<()>> {
    if tokio::runtime::Handle::try_current().is_err() {
        return None;
    }
    let mut rx = td_client.subscribe_updates();
    Some(tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(update) => {
                    let emitted = {
                        let mut guard = state.write().await;
                        guard.apply_td_update(update)
                    };
                    for ev in emitted {
                        let _ = events_tx.send(ev);
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "TDLib update subscriber lagged");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    }))
}
