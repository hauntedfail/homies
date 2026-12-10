//! Engine initialization and background gateway synchronization.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use homies_hermes::{FleetRegistry, GatewayClient};
use homies_security::{KeyStore, MasterKey};
use tokio::sync::{broadcast, Mutex as AsyncMutex, RwLock};
use tokio::time::interval;

use super::HomiesEngine;
use crate::dto::CoreEvent;
use crate::error::CoreResult;
use crate::state::{AppState, GatewayRuntimeState};
use crate::store::LocalIndexStore;

const EVENT_CHANNEL_CAPACITY: usize = 512;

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
}
