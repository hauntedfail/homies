//! Account management, pre-auth privacy/proxy, and chat list command handlers on [`HomiesEngine`].

use std::collections::BTreeMap;

use homies_security::{
    ensure_account_db_key, unwrap_master_key, PrivacyAudit, ProxyConfig, ProxyKind,
};
use homies_tdlib::{
    ChatList, ChatNotificationSettings, ChatPosition, DraftMessage, FormattedText,
    PrivacyStartupConfig, TdProxyRequest, TdProxyType, TdTransport,
};
use serde_json::json;
use uuid::Uuid;

use crate::dto::CoreEvent;
use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};
use crate::state::MAX_VIEWPORT_MESSAGES;
use crate::state_tdlib::summarize_chat;
use crate::store::StoredAccount;

impl<T: TdTransport + 'static> HomiesEngine<T> {
    pub(crate) async fn handle_add_account(
        &self,
        account_id: Option<String>,
        display_name: String,
        phone_hint: Option<String>,
    ) -> CoreResult<CoreEvent> {
        let id = account_id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let _ = ensure_account_db_key(self.keystore.as_ref(), &id)?;
        {
            let store = self
                .store
                .lock()
                .map_err(|_| CoreError::InvalidCommand("local index mutex poisoned".into()))?;
            store.save_account(&StoredAccount {
                id: id.clone(),
                display_name: display_name.clone(),
                phone_hint: phone_hint.clone(),
            })?;
        }
        let snapshot = {
            let mut state = self.state.write().await;
            state.upsert_account(id, display_name, phone_hint);
            state.snapshot()
        };
        let ev = CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_switch_account(&self, account_id: String) -> CoreResult<CoreEvent> {
        let cached_chats = {
            let store = self
                .store
                .lock()
                .map_err(|_| CoreError::InvalidCommand("local index mutex poisoned".into()))?;
            store.load_chats(&account_id)?
        };
        let (ev, snapshot) = {
            let mut state = self.state.write().await;
            let ev = state.switch_account(&account_id)?;
            for chat in cached_chats {
                state.hydrate_chat_summary(chat);
            }
            (ev, state.snapshot())
        };
        self.emit(ev.clone());
        self.emit(CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        });
        Ok(ev)
    }

    pub(crate) async fn handle_unlock_passcode(&self, passcode: &str) -> CoreResult<CoreEvent> {
        let maybe_wrap = self
            .passcode_wrap
            .lock()
            .map_err(|_| CoreError::InvalidCommand("passcode wrap mutex poisoned".into()))?
            .clone();
        let wrap = maybe_wrap.ok_or_else(|| {
            CoreError::InvalidCommand(
                "no passcode configured; enroll a passcode before unlocking".into(),
            )
        })?;
        let _ = unwrap_master_key(&wrap, passcode)?;
        let snapshot = {
            let mut state = self.state.write().await;
            state.locked = false;
            state.snapshot()
        };
        let ev = CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_add_proxy(&self, proxy: ProxyConfig) -> CoreResult<CoreEvent> {
        proxy.validate()?;
        let td_proxy = to_td_proxy(&proxy);
        let (kill_switch, snapshot) = {
            let mut state = self.state.write().await;
            state.network_policy.set_proxy(Some(proxy))?;
            (state.network_policy.kill_switch_enabled, state.snapshot())
        };
        if let Err(err) = self
            .td_client
            .apply_privacy_startup(Some(&td_proxy), kill_switch)
            .await
        {
            return Err(self.fail_telegram(None, err).await);
        }
        self.emit(CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        });
        Ok(self.emit_ack("add_proxy", json!({ "enabled": td_proxy.enable })))
    }

    pub(crate) async fn handle_set_kill_switch(&self, enabled: bool) -> CoreResult<CoreEvent> {
        let active_proxy = {
            let mut state = self.state.write().await;
            state.network_policy.set_kill_switch(enabled);
            state.network_policy.active_proxy().map(to_td_proxy)
        };
        if let Err(err) = self
            .td_client
            .apply_privacy_startup(active_proxy.as_ref(), enabled)
            .await
        {
            return Err(self.fail_telegram(None, err).await);
        }
        let snapshot = self.snapshot().await;
        let ev = CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_configure_privacy(
        &self,
        config: PrivacyStartupConfig,
    ) -> CoreResult<CoreEvent> {
        let mut opts = BTreeMap::new();
        opts.insert(
            "disable_network_statistics".to_string(),
            config.disable_network_statistics,
        );
        opts.insert(
            "disable_persistent_network_statistics".to_string(),
            config.disable_persistent_network_statistics,
        );
        opts.insert("disable_top_chats".to_string(), config.disable_top_chats);
        opts.insert(
            "ignore_inline_thumbnails".to_string(),
            config.ignore_inline_thumbnails,
        );
        opts.insert("ignore_file_names".to_string(), config.ignore_file_names);
        opts.insert("use_pfs".to_string(), config.use_pfs);
        opts.insert(
            "use_storage_optimizer".to_string(),
            config.use_storage_optimizer,
        );
        {
            let state = self.state.read().await;
            let _ = PrivacyAudit::audit_startup(&state.network_policy, &opts)?;
        }
        if let Err(err) = self.td_client.apply_privacy_config(&config).await {
            return Err(self.fail_telegram(None, err).await);
        }
        Ok(self.emit_ack("configure_privacy", json!({ "zero_telemetry_verified": true })))
    }

    pub(crate) async fn handle_open_chat(&self, chat_id: i64) -> CoreResult<CoreEvent> {
        let prev = self.state.read().await.open_chat_id;
        if let Some(old_id) = prev {
            if old_id != chat_id {
                let _ = self.td_client.close_chat(old_id).await;
            }
        }
        if let Err(err) = self.td_client.open_chat(chat_id).await {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let history = match self
            .td_client
            .get_chat_history(chat_id, 0, 0, MAX_VIEWPORT_MESSAGES as i32, false)
            .await
        {
            Ok(msgs) => msgs,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        let (ev, snapshot) = {
            let mut state = self.state.write().await;
            let ev = state.set_open_chat_window(chat_id, history, false);
            (ev, state.snapshot())
        };
        self.emit(CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        });
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_load_more_history(
        &self,
        chat_id: i64,
        from_message_id: Option<i64>,
        limit: i32,
    ) -> CoreResult<CoreEvent> {
        let cursor = match from_message_id {
            Some(id) => id,
            None => self
                .state
                .read()
                .await
                .open_chat_oldest_message_id
                .unwrap_or(0),
        };
        let bounded = limit.clamp(1, MAX_VIEWPORT_MESSAGES as i32);
        let older = match self
            .td_client
            .get_chat_history(chat_id, cursor, 0, bounded, false)
            .await
        {
            Ok(msgs) => msgs,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };
        let ev = {
            let mut state = self.state.write().await;
            state.set_open_chat_window(chat_id, older, true)
        };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_toggle_pin_chat(
        &self,
        chat_list: ChatList,
        chat_id: i64,
        is_pinned: bool,
    ) -> CoreResult<CoreEvent> {
        if let Err(err) = self
            .td_client
            .toggle_chat_is_pinned(chat_list, chat_id, is_pinned)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            let active_id = state.active_account_id.clone();
            let summary = state.chats.get_mut(&chat_id).map(|rec| {
                rec.chat.is_pinned = is_pinned;
                summarize_chat(rec)
            });
            if let (Some(acc_id), Some(chat)) = (active_id, summary.as_ref()) {
                if let Ok(store) = self.store.lock() {
                    let _ = store.save_chat(&acc_id, chat);
                }
            }
            summary
        };
        if let Some(chat) = updated {
            let ev = CoreEvent::ChatUpdated { chat };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "toggle_pin_chat",
                json!({ "chat_id": chat_id, "is_pinned": is_pinned }),
            ))
        }
    }

    pub(crate) async fn handle_toggle_archive_chat(
        &self,
        chat_id: i64,
        archive: bool,
    ) -> CoreResult<CoreEvent> {
        let target_list = if archive {
            ChatList::Archive
        } else {
            ChatList::Main
        };
        if let Err(err) = self.td_client.add_chat_to_list(chat_id, target_list).await {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state.chats.get_mut(&chat_id).map(|rec| {
                rec.chat
                    .positions
                    .retain(|p| p.list != ChatList::Archive && p.list != ChatList::Main);
                rec.chat.positions.push(ChatPosition {
                    list: target_list,
                    order: 1,
                    is_pinned: rec.chat.is_pinned,
                });
                summarize_chat(rec)
            })
        };
        if let Some(chat) = updated {
            let ev = CoreEvent::ChatUpdated { chat };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "toggle_archive_chat",
                json!({ "chat_id": chat_id, "archived": archive }),
            ))
        }
    }

    pub(crate) async fn handle_set_chat_mute(
        &self,
        chat_id: i64,
        mute_for: i32,
        use_default_mute_for: bool,
    ) -> CoreResult<CoreEvent> {
        let settings = ChatNotificationSettings {
            mute_for,
            use_default_mute_for,
        };
        if let Err(err) = self
            .td_client
            .set_chat_notification_settings(chat_id, &settings)
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state.chats.get_mut(&chat_id).map(|rec| {
                rec.chat.mute_for = mute_for;
                summarize_chat(rec)
            })
        };
        if let Some(chat) = updated {
            let ev = CoreEvent::ChatUpdated { chat };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "set_chat_mute",
                json!({ "chat_id": chat_id, "mute_for": mute_for }),
            ))
        }
    }

    pub(crate) async fn handle_set_chat_draft(
        &self,
        chat_id: i64,
        message_thread_id: i64,
        text: Option<String>,
        reply_to_message_id: Option<i64>,
    ) -> CoreResult<CoreEvent> {
        let cleaned = text.filter(|s| !s.is_empty());
        let draft_msg = cleaned.as_ref().map(|body| DraftMessage {
            reply_to_message_id,
            date: 0,
            text: FormattedText::plain(body.clone()),
        });
        if let Err(err) = self
            .td_client
            .set_chat_draft_message(chat_id, message_thread_id, draft_msg.as_ref())
            .await
        {
            return Err(self.fail_telegram(Some(chat_id), err).await);
        }
        let active_id = self
            .state
            .read()
            .await
            .active_account_id
            .clone()
            .unwrap_or_else(|| "default".to_string());
        if let Ok(store) = self.store.lock() {
            match cleaned.as_deref() {
                Some(body) => {
                    let _ = store.save_draft(&active_id, chat_id, message_thread_id, body);
                }
                None => {
                    let _ = store.delete_draft(&active_id, chat_id, message_thread_id);
                }
            }
        }
        let mut state = self.state.write().await;
        if let Some(rec) = state.chats.get_mut(&chat_id) {
            rec.draft_text = cleaned;
            let ev = CoreEvent::ChatUpdated {
                chat: summarize_chat(rec),
            };
            self.emit(ev.clone());
            return Ok(ev);
        }
        Ok(self.emit_ack("set_chat_draft", json!({ "chat_id": chat_id })))
    }
}

fn to_td_proxy(proxy: &ProxyConfig) -> TdProxyRequest {
    let proxy_type = match &proxy.kind {
        ProxyKind::Socks5 { username, password } => TdProxyType::Socks5 {
            username: username.clone().unwrap_or_default(),
            password: password.clone().unwrap_or_default(),
        },
        ProxyKind::Http {
            username,
            password,
            http_only,
        } => TdProxyType::Http {
            username: username.clone().unwrap_or_default(),
            password: password.clone().unwrap_or_default(),
            http_only: *http_only,
        },
        ProxyKind::MtProto { secret } => TdProxyType::Mtproto {
            secret: secret.clone(),
        },
    };
    TdProxyRequest {
        server: proxy.server.clone(),
        port: proxy.port,
        enable: proxy.enabled,
        proxy_type,
    }
}
