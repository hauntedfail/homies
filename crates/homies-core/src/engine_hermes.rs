//! Plane B (direct Hermes Agent gateway) command handlers and isolated event pump on [`HomiesEngine`].

use std::sync::Arc;

use homies_hermes::{AgentEndpoint, GatewayConnection, GatewayEvent};
use homies_tdlib::TdTransport;
use serde_json::{json, Value};
use tokio::sync::broadcast;

use crate::dto::CoreEvent;
use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};

fn token_keystore_key(agent_id: &str) -> String {
    format!("hermes-token:{agent_id}")
}

async fn emit_agent_disconnected(
    state_arc: &Arc<tokio::sync::RwLock<crate::state::AppState>>,
    events_tx: &broadcast::Sender<CoreEvent>,
    agent_id: &str,
) {
    let disconnected = {
        let mut state = state_arc.write().await;
        state.agent_plane.mark_disconnected(
            agent_id,
            Some("Hermes gateway connection closed".to_string()),
        )
    };
    if let Some(session) = disconnected {
        let _ = events_tx.send(CoreEvent::AgentPlaneUpdated {
            session: Box::new(session),
        });
    }
}

impl<T: TdTransport + 'static> HomiesEngine<T> {
    pub(crate) async fn handle_register_agent(
        &self,
        endpoint: AgentEndpoint,
        session_token: Option<String>,
    ) -> CoreResult<CoreEvent> {
        endpoint.validate()?;

        {
            let mut fleet = self
                .fleet
                .lock()
                .map_err(|_| CoreError::plane("hermes", "fleet registry mutex poisoned"))?;
            fleet.upsert(endpoint.clone())?;
        }

        {
            let store = self
                .store
                .lock()
                .map_err(|_| CoreError::plane("hermes", "local index mutex poisoned"))?;
            store.save_agent_endpoint(&endpoint)?;
        }

        if let Some(token) = session_token {
            if !token.trim().is_empty() {
                self.keystore
                    .set_secret(&token_keystore_key(&endpoint.id), token.trim())?;
            }
        }

        let session = {
            let mut state = self.state.write().await;
            state.agent_plane.upsert_endpoint(&endpoint)
        };
        let event = CoreEvent::AgentPlaneUpdated { session: Box::new(session) };
        self.emit(event.clone());
        Ok(event)
    }

    pub(crate) async fn handle_remove_agent(&self, agent_id: String) -> CoreResult<CoreEvent> {
        let _ = self.handle_disconnect_agent(agent_id.clone()).await;

        {
            let mut fleet = self
                .fleet
                .lock()
                .map_err(|_| CoreError::plane("hermes", "fleet registry mutex poisoned"))?;
            fleet.remove(&agent_id);
        }
        {
            let store = self
                .store
                .lock()
                .map_err(|_| CoreError::plane("hermes", "local index mutex poisoned"))?;
            store.delete_agent_endpoint(&agent_id)?;
        }
        let _ = self.keystore.delete_secret(&token_keystore_key(&agent_id));

        let snapshot = {
            let mut state = self.state.write().await;
            state.agent_plane.remove_endpoint(&agent_id);
            state.snapshot()
        };
        let event = CoreEvent::StateUpdated {
            snapshot: Box::new(snapshot),
        };
        self.emit(event.clone());
        Ok(event)
    }

    pub(crate) async fn handle_connect_agent(
        &self,
        agent_id: String,
        session_token: Option<String>,
    ) -> CoreResult<CoreEvent> {
        let endpoint = {
            let fleet = self
                .fleet
                .lock()
                .map_err(|_| CoreError::plane("hermes", "fleet registry mutex poisoned"))?;
            fleet
                .find(&agent_id)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("agent '{agent_id}' is not registered")))?
        };

        let resolved_token = match session_token {
            Some(tok) if !tok.trim().is_empty() => tok,
            _ => self
                .keystore
                .get_secret(&token_keystore_key(&agent_id))?
                .map(|z| z.to_string())
                .ok_or_else(|| {
                    CoreError::InvalidCommand(format!(
                        "no session token available for Hermes agent '{agent_id}'"
                    ))
                })?,
        };

        let conn = match self.gateway_client.connect(&endpoint, &resolved_token).await {
            Ok(conn) => conn,
            Err(err) => {
                let err_ev = {
                    let mut state = self.state.write().await;
                    state
                        .agent_plane
                        .record_error(Some(&agent_id), err.to_string(), true)
                };
                self.emit(err_ev);
                return Err(CoreError::Hermes(err));
            }
        };

        // Subscribe before spawning to guarantee zero missed streaming events.
        let mut rx = conn.subscribe();
        let ready = conn.ready_payload().clone();
        let conn_watch = conn.clone();

        if let Some(prev_task) = self.hermes_tasks.lock().await.remove(&agent_id) {
            prev_task.abort();
        }
        if let Some(prev_conn) = self.connections.lock().await.insert(agent_id.clone(), conn) {
            let _ = prev_conn.close().await;
        }

        let ready_events = {
            let mut state = self.state.write().await;
            state.agent_plane.upsert_endpoint(&endpoint);
            state
                .agent_plane
                .apply_hermes_event(&agent_id, GatewayEvent::Ready(ready))
        };
        for ev in &ready_events {
            self.emit(ev.clone());
        }

        let state_arc = Arc::clone(&self.state);
        let events_tx = self.events_tx.clone();
        let task_agent_id = agent_id.clone();
        let handle = tokio::spawn(async move {
            let mut liveness = tokio::time::interval(std::time::Duration::from_millis(50));
            liveness.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    recv_res = rx.recv() => {
                        match recv_res {
                            Ok(gw_event) => {
                                let emitted = {
                                    let mut state = state_arc.write().await;
                                    state.apply_hermes_event(&task_agent_id, gw_event)
                                };
                                for ev in emitted {
                                    let _ = events_tx.send(ev);
                                }
                            }
                            Err(broadcast::error::RecvError::Lagged(skipped)) => {
                                tracing::warn!(
                                    agent_id = %task_agent_id,
                                    skipped,
                                    "Hermes event subscriber lagged"
                                );
                            }
                            Err(broadcast::error::RecvError::Closed) => {
                                emit_agent_disconnected(&state_arc, &events_tx, &task_agent_id).await;
                                break;
                            }
                        }
                    }
                    _ = liveness.tick() => {
                        if !conn_watch.is_connected() {
                            emit_agent_disconnected(&state_arc, &events_tx, &task_agent_id).await;
                            break;
                        }
                    }
                }
            }
        });
        self.hermes_tasks.lock().await.insert(agent_id, handle);

        Ok(ready_events
            .into_iter()
            .next()
            .unwrap_or_else(|| self.emit_ack("connect_agent", json!({ "connected": true }))))
    }

    pub(crate) async fn handle_disconnect_agent(&self, agent_id: String) -> CoreResult<CoreEvent> {
        if let Some(task) = self.hermes_tasks.lock().await.remove(&agent_id) {
            task.abort();
        }
        if let Some(conn) = self.connections.lock().await.remove(&agent_id) {
            let _ = conn.close().await;
        }
        let session = {
            let mut state = self.state.write().await;
            state.agent_plane.mark_disconnected(&agent_id, None)
        };
        if let Some(session) = session {
            let ev = CoreEvent::AgentPlaneUpdated { session: Box::new(session) };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack("disconnect_agent", json!({ "agent_id": agent_id })))
        }
    }

    pub(crate) async fn handle_send_agent_message(
        &self,
        agent_id: String,
        session_id: Option<String>,
        text: String,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        {
            let mut state = self.state.write().await;
            state.agent_plane.clear_stream_for_new_run(&agent_id);
        }
        let result = match conn.send_message(session_id.as_deref(), &text).await {
            Ok(val) => val,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        Ok(self.emit_ack(
            "send_agent_message",
            json!({ "agent_id": agent_id, "result": result }),
        ))
    }

    pub(crate) async fn handle_respond_agent_prompt(
        &self,
        agent_id: String,
        request_id: String,
        result: Value,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        if let Err(err) = conn.respond_server_request(&request_id, result).await {
            return Err(self.fail_agent(&agent_id, err).await);
        }
        let updated = {
            let mut state = self.state.write().await;
            state.agent_plane.resolve_prompt(&agent_id, &request_id)
        };
        if let Some(session) = updated {
            let ev = CoreEvent::AgentPlaneUpdated { session: Box::new(session) };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "respond_agent_prompt",
                json!({ "agent_id": agent_id, "request_id": request_id }),
            ))
        }
    }

    pub(crate) async fn handle_list_agent_profiles(&self, agent_id: String) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let profiles = match conn.profiles_list().await {
            Ok(list) => list,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        let session = {
            let mut state = self.state.write().await;
            state.agent_plane.set_profiles(&agent_id, profiles)
        };
        if let Some(session) = session {
            let ev = CoreEvent::AgentPlaneUpdated { session: Box::new(session) };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack("list_agent_profiles", json!({ "agent_id": agent_id })))
        }
    }

    pub(crate) async fn handle_load_agent_transcript(
        &self,
        agent_id: String,
        session_id: String,
        cursor: Option<String>,
        limit: Option<u32>,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let page = match conn
            .session_transcript(&session_id, cursor.as_deref(), limit)
            .await
        {
            Ok(page) => page,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        Ok(self.emit_ack("load_agent_transcript", serde_json::to_value(page)?))
    }

    pub(crate) async fn handle_list_subagents(&self, agent_id: String) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let subagents = match conn.subagent_list().await {
            Ok(list) => list,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        let session = {
            let mut state = self.state.write().await;
            state.agent_plane.set_subagents(&agent_id, subagents)
        };
        if let Some(session) = session {
            let ev = CoreEvent::AgentPlaneUpdated { session: Box::new(session) };
            self.emit(ev.clone());
            Ok(ev)
        } else {
            Ok(self.emit_ack("list_subagents", json!({ "agent_id": agent_id })))
        }
    }

    pub(crate) async fn handle_tail_subagent(
        &self,
        agent_id: String,
        subagent_id: String,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let detail = match conn.subagent_tail(&subagent_id).await {
            Ok(val) => val,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        Ok(self.emit_ack("tail_subagent", detail))
    }

    pub(crate) async fn handle_steer_subagent(
        &self,
        agent_id: String,
        subagent_id: String,
        message: String,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let detail = match conn.subagent_steer(&subagent_id, &message).await {
            Ok(val) => val,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        Ok(self.emit_ack("steer_subagent", detail))
    }

    pub(crate) async fn handle_interrupt_subagent(
        &self,
        agent_id: String,
        subagent_id: String,
    ) -> CoreResult<CoreEvent> {
        let conn = self.require_agent_connection(&agent_id).await?;
        let detail = match conn.subagent_interrupt(&subagent_id).await {
            Ok(val) => val,
            Err(err) => return Err(self.fail_agent(&agent_id, err).await),
        };
        Ok(self.emit_ack("interrupt_subagent", detail))
    }

    async fn require_agent_connection(&self, agent_id: &str) -> CoreResult<GatewayConnection> {
        let conn = self.connections.lock().await.get(agent_id).cloned();
        match conn {
            Some(c) if c.is_connected() => Ok(c),
            _ => {
                let err = homies_hermes::HermesError::Disconnected;
                Err(self.fail_agent(agent_id, err).await)
            }
        }
    }

    async fn fail_agent(&self, agent_id: &str, err: homies_hermes::HermesError) -> CoreError {
        let disconnected = matches!(
            err,
            homies_hermes::HermesError::Closed
                | homies_hermes::HermesError::Disconnected
                | homies_hermes::HermesError::WebSocket(_)
        );
        let ev = {
            let mut state = self.state.write().await;
            state
                .agent_plane
                .record_error(Some(agent_id), err.to_string(), disconnected)
        };
        self.emit(ev);
        CoreError::Hermes(err)
    }
}
