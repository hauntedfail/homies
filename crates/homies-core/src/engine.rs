//! Core UI-agnostic domain engine coordinating multi-gateway Hermes & Conduit state,
//! encrypted `LocalIndexStore`, `KeyStore`, and live background synchronization.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use homies_hermes::{FleetRegistry, GatewayClient, GatewayConnection, GatewayHttpClient};
use homies_security::{unwrap_master_key, wrap_master_key, DerivedWrap, KeyStore, MasterKey};
use tokio::sync::{broadcast, Mutex as AsyncMutex, RwLock};
use tokio::task::JoinHandle;
use tokio::time::interval;

use crate::dto::{AppStateSnapshot, CoreCommand, CoreEvent};
use crate::error::{CoreError, CoreResult};
use crate::state::{AppState, GatewayRuntimeState};
use crate::store::LocalIndexStore;

const EVENT_CHANNEL_CAPACITY: usize = 512;

pub(crate) struct ConnectedGateway {
    pub http: GatewayHttpClient,
    pub ws: GatewayConnection,
    pub ws_task: JoinHandle<()>,
    pub display_name: String,
}

impl Drop for ConnectedGateway {
    fn drop(&mut self) {
        self.ws_task.abort();
    }
}

/// UI-agnostic multi-gateway domain engine for the Homies Conduit wrapper.
pub struct HomiesEngine {
    pub(crate) gateway_client: GatewayClient,
    pub(crate) fleet: Mutex<FleetRegistry>,
    pub(crate) connections: AsyncMutex<HashMap<String, ConnectedGateway>>,
    pub(crate) keystore: Arc<dyn KeyStore>,
    pub(crate) store: Mutex<LocalIndexStore>,
    pub(crate) state: Arc<RwLock<AppState>>,
    pub(crate) events_tx: broadcast::Sender<CoreEvent>,
    pub(crate) passcode_wrap: Mutex<Option<DerivedWrap>>,
    master_key: MasterKey,
    sync_task: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for HomiesEngine {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.sync_task.lock() {
            if let Some(handle) = guard.take() {
                handle.abort();
            }
        }
    }
}

impl HomiesEngine {
    /// Initializes a new `HomiesEngine`, hydrating persisted gateways, prefs, and drafts.
    pub fn new(
        keystore: Arc<dyn KeyStore>,
        store: LocalIndexStore,
        master_key: MasterKey,
    ) -> CoreResult<Self> {
        let gateway_client = GatewayClient::new()?;
        let (events_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);

        let mut initial_state = AppState::new(store.salvaged_from_corruption());
        initial_state.prefs = store.load_conversation_prefs()?;
        initial_state.drafts_text = store.load_all_drafts()?;

        let mut fleet = FleetRegistry::new();
        for endpoint in store.load_agent_endpoints()? {
            let id = endpoint.id.clone();
            fleet.upsert(endpoint)?;
            initial_state.gateways.insert(
                id.clone(),
                GatewayRuntimeState {
                    endpoint_id: id,
                    ..Default::default()
                },
            );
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

        let engine = Self {
            gateway_client,
            fleet: Mutex::new(fleet),
            connections: AsyncMutex::new(HashMap::new()),
            keystore,
            store: Mutex::new(store),
            state,
            events_tx,
            passcode_wrap: Mutex::new(persisted_passcode_wrap),
            master_key,
            sync_task: Mutex::new(None),
        };

        if let Some(ev) = salvaged_event {
            engine.emit(ev);
        }
        Ok(engine)
    }

    /// Starts the background 2s active-room / 10s fleet synchronization loop.
    pub fn start_background_sync(self: &Arc<Self>) {
        let mut guard = self.sync_task.lock().expect("sync_task lock");
        if guard.is_some() {
            return;
        }
        let weak = Arc::downgrade(self);
        let handle = tokio::spawn(async move {
            let mut ticker = interval(Duration::from_secs(2));
            ticker.tick().await;
            let mut tick_count: u64 = 0;
            loop {
                ticker.tick().await;
                let Some(engine) = weak.upgrade() else {
                    break;
                };
                if engine.state.read().await.locked {
                    continue;
                }
                tick_count = tick_count.wrapping_add(1);
                if tick_count.is_multiple_of(5) {
                    let _ = engine.refresh_all_gateways().await;
                } else {
                    let _ = engine.sync_open_group_if_needed().await;
                }
            }
        });
        *guard = Some(handle);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events_tx.subscribe()
    }

    pub async fn snapshot(&self) -> AppStateSnapshot {
        let fleet = self.fleet.lock().expect("fleet lock").clone();
        self.state.read().await.snapshot(&fleet)
    }

    pub(crate) fn emit(&self, event: CoreEvent) {
        let _ = self.events_tx.send(event);
    }

    pub(crate) async fn emit_state(&self) {
        let snap = self.snapshot().await;
        self.emit(CoreEvent::StateUpdated {
            snapshot: Box::new(snap),
        });
    }

    pub fn gateway_count(&self) -> usize {
        self.fleet.lock().expect("fleet lock").list().len()
    }

    /// Auto-connect all enabled gateways on startup in parallel.
    pub async fn auto_connect_gateways(self: &Arc<Self>) {
        if self.state.read().await.locked {
            return;
        }
        let ids: Vec<String> = {
            let fleet = self.fleet.lock().expect("fleet lock");
            fleet
                .enabled_endpoints()
                .into_iter()
                .map(|ep| ep.id.clone())
                .collect()
        };
        let mut tasks = Vec::new();
        for id in ids {
            let eng = Arc::clone(self);
            tasks.push(tokio::spawn(async move {
                let _ = eng.connect_gateway(&id).await;
            }));
        }
        for t in tasks {
            let _ = t.await;
        }
    }

    /// Dispatches a typed `CoreCommand` into the domain engine.
    pub async fn dispatch(self: &Arc<Self>, command: CoreCommand) -> CoreResult<CoreEvent> {
        if self.state.read().await.locked
            && !matches!(command, CoreCommand::UnlockWithPasscode { .. })
        {
            return Err(CoreError::Locked(
                "Homies is locked; unlock with passcode first".to_string(),
            ));
        }

        match command {
            CoreCommand::SetPasscode { passcode } => self.handle_set_passcode(&passcode).await?,
            CoreCommand::LockApp => self.handle_lock_app().await?,
            CoreCommand::UnlockWithPasscode { passcode } => {
                self.handle_unlock_with_passcode(&passcode).await?
            }
            CoreCommand::RegisterGateway {
                endpoint,
                secret,
                cf_access_client_secret,
            } => {
                self.register_gateway(endpoint, &secret, cf_access_client_secret.as_deref())
                    .await?;
            }
            CoreCommand::ImportConduitUri {
                uri,
                gateway_id,
                display_name,
            } => {
                self.import_conduit_uri(&uri, gateway_id.as_deref(), display_name.as_deref())
                    .await?;
            }
            CoreCommand::AutoImportLocal => {
                let _ = self.auto_import_local_sources().await?;
            }
            CoreCommand::UpdateGatewaySecret {
                gateway_id,
                secret,
                cf_access_client_secret,
            } => {
                self.update_gateway_secret(
                    &gateway_id,
                    &secret,
                    cf_access_client_secret.as_deref(),
                )
                .await?;
            }
            CoreCommand::RemoveGateway { gateway_id } => self.remove_gateway(&gateway_id).await?,
            CoreCommand::ConnectGateway { gateway_id } => self.connect_gateway(&gateway_id).await?,
            CoreCommand::DisconnectGateway { gateway_id } => {
                self.disconnect_gateway(&gateway_id).await?;
            }
            CoreCommand::RefreshAll => self.refresh_all_gateways().await?,
            CoreCommand::SetupGatewayMultiplayer {
                gateway_id,
                profile,
                interrupt,
            } => {
                self.setup_gateway_multiplayer(&gateway_id, profile.as_deref(), interrupt)
                    .await?;
            }
            CoreCommand::LinkGateways {
                host_gateway_id,
                target_gateway_id,
                mark_own,
            } => {
                self.link_gateways(&host_gateway_id, &target_gateway_id, mark_own)
                    .await?;
            }
            CoreCommand::SetGatewayLinkOwn {
                gateway_id,
                link_id,
                own,
            } => {
                self.set_gateway_link_own(&gateway_id, &link_id, own)
                    .await?;
            }
            CoreCommand::UnlinkGateway {
                gateway_id,
                link_id,
            } => {
                self.unlink_gateway(&gateway_id, &link_id).await?;
            }
            CoreCommand::OpenConversation { conversation_id } => {
                self.open_conversation(&conversation_id).await?;
            }
            CoreCommand::LoadMoreMessages { conversation_id } => {
                self.load_more_messages(&conversation_id).await?;
            }
            CoreCommand::CreateDirectChat {
                gateway_id,
                profile,
                title,
                model,
                reasoning_effort,
            } => {
                self.create_direct_chat(
                    &gateway_id,
                    profile.as_deref(),
                    title.as_deref(),
                    model.as_deref(),
                    reasoning_effort.as_deref(),
                )
                .await?;
            }
            CoreCommand::SendMessage {
                conversation_id,
                text,
                thread_id,
                model,
                reasoning_effort,
            } => {
                self.send_message(
                    &conversation_id,
                    &text,
                    thread_id.as_deref(),
                    model.as_deref(),
                    reasoning_effort.as_deref(),
                )
                .await?;
            }
            CoreCommand::StopConversation { conversation_id } => {
                self.stop_conversation(&conversation_id).await?;
            }
            CoreCommand::TogglePinConversation {
                conversation_id,
                is_pinned,
            } => {
                self.toggle_pref(&conversation_id, Some(is_pinned), None)
                    .await?;
            }
            CoreCommand::ToggleArchiveConversation {
                conversation_id,
                is_archived,
            } => {
                self.toggle_pref(&conversation_id, None, Some(is_archived))
                    .await?;
            }
            CoreCommand::SetConversationDraft {
                conversation_id,
                text,
            } => {
                self.set_conversation_draft(&conversation_id, &text).await?;
            }
            CoreCommand::CreateGroup {
                name,
                host_gateway_id,
                members,
                mark_own_fleet,
            } => {
                self.create_group(&name, &host_gateway_id, &members, mark_own_fleet)
                    .await?;
            }
            CoreCommand::RenameGroup { room_id, name } => {
                self.rename_group(&room_id, &name).await?;
            }
            CoreCommand::DisbandGroup { room_id } => self.disband_group(&room_id).await?,
            CoreCommand::LeaveGroup {
                gateway_id,
                link_id,
                room_id,
            } => {
                self.leave_group(&gateway_id, &link_id, &room_id).await?;
            }
            CoreCommand::AcceptGroupInvite {
                gateway_id,
                link_id,
                room_id,
                profiles,
            } => {
                self.accept_group_invite(&gateway_id, &link_id, &room_id, &profiles)
                    .await?;
            }
            CoreCommand::DeclineGroupInvite {
                gateway_id,
                link_id,
                room_id,
            } => {
                self.decline_group_invite(&gateway_id, &link_id, &room_id)
                    .await?;
            }
            CoreCommand::UpdateRoomMemberChoices {
                gateway_id,
                room_id,
                profile,
                choices,
            } => {
                self.update_room_member_choices(&gateway_id, &room_id, profile.as_deref(), choices)
                    .await?;
            }
            CoreCommand::RemoveGroupMember { room_id, member } => {
                self.remove_group_member(&room_id, &member).await?;
            }
            CoreCommand::RespondWaiting {
                item_id,
                choice,
                answer_text,
            } => {
                self.respond_waiting(&item_id, &choice, answer_text.as_deref())
                    .await?;
            }
            CoreCommand::ListSubagents { gateway_id } => {
                self.list_subagents(&gateway_id).await?;
            }
            CoreCommand::TailSubagent {
                gateway_id,
                subagent_id,
            } => {
                self.tail_subagent(&gateway_id, &subagent_id).await?;
            }
        }

        let snap = self.snapshot().await;
        let event = CoreEvent::StateUpdated {
            snapshot: Box::new(snap),
        };
        self.emit(event.clone());
        Ok(event)
    }

    async fn handle_set_passcode(&self, passcode: &str) -> CoreResult<()> {
        let wrap = wrap_master_key(&self.master_key, passcode)?;
        self.store
            .lock()
            .expect("store lock")
            .save_passcode_wrap(&wrap)?;
        *self.passcode_wrap.lock().expect("passcode lock") = Some(wrap);
        Ok(())
    }

    async fn handle_lock_app(&self) -> CoreResult<()> {
        self.state.write().await.locked = true;
        Ok(())
    }

    async fn handle_unlock_with_passcode(&self, passcode: &str) -> CoreResult<()> {
        let wrap_opt = self.passcode_wrap.lock().expect("passcode lock").clone();
        if let Some(wrap) = wrap_opt {
            let derived = unwrap_master_key(&wrap, passcode)?;
            if derived != self.master_key {
                return Err(CoreError::InvalidCommand("Incorrect passcode".to_string()));
            }
        }
        self.state.write().await.locked = false;
        Ok(())
    }
}

pub(crate) fn gateway_secret_account(id: &str) -> String {
    format!("homies:gw:{id}:secret")
}

pub(crate) fn gateway_cf_secret_account(id: &str) -> String {
    format!("homies:gw:{id}:cf_secret")
}
