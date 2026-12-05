//! Plane B (direct Hermes Agent gateway) isolated state reducer.

use std::collections::BTreeMap;

use homies_hermes::{AgentEndpoint, GatewayEvent, ProfileInfo, SubagentInfo};

use crate::dto::{AgentSessionView, AgentToolEventView, CoreEvent};

/// Isolated Plane B state tracking all registered Hermes Agent sessions independently of Telegram.
#[derive(Debug, Clone, Default)]
pub struct AgentPlaneState {
    agents: BTreeMap<String, AgentSessionView>,
    last_error: Option<String>,
}

impl AgentPlaneState {
    /// Creates an empty Plane B agent state container.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates metadata for a registered Hermes endpoint without resetting active streams.
    pub fn upsert_endpoint(&mut self, endpoint: &AgentEndpoint) -> AgentSessionView {
        let entry = self
            .agents
            .entry(endpoint.id.clone())
            .or_insert_with(|| new_agent_view(endpoint));
        entry.display_name = endpoint.display_name.clone();
        entry.base_http_url = endpoint.base_http_url.clone();
        entry.profile = endpoint.profile.clone();
        entry.role_tag = endpoint.role_tag.clone();
        entry.enabled = endpoint.enabled;
        entry.clone()
    }

    /// Removes an agent session from Plane B state.
    pub fn remove_endpoint(&mut self, agent_id: &str) -> bool {
        self.agents.remove(agent_id).is_some()
    }

    /// Returns a reference to an agent session view by ID.
    pub fn get(&self, agent_id: &str) -> Option<&AgentSessionView> {
        self.agents.get(agent_id)
    }

    /// Marks a specific agent disconnected without touching any other agent or Plane A state.
    pub fn mark_disconnected(
        &mut self,
        agent_id: &str,
        reason: Option<String>,
    ) -> Option<AgentSessionView> {
        let session = self.agents.get_mut(agent_id)?;
        session.connected = false;
        if let Some(err) = reason {
            session.last_error = Some(err.clone());
            self.last_error = Some(err);
        }
        Some(session.clone())
    }

    /// Clears transient delta buffers before dispatching a fresh prompt to `agent_id`.
    pub fn clear_stream_for_new_run(&mut self, agent_id: &str) {
        if let Some(session) = self.agents.get_mut(agent_id) {
            session.streaming_thinking.clear();
            session.streaming_text.clear();
            session.last_error = None;
        }
    }

    /// Removes a resolved interactive `srq-<n>` prompt from `agent_id`.
    pub fn resolve_prompt(
        &mut self,
        agent_id: &str,
        request_id: &str,
    ) -> Option<AgentSessionView> {
        let session = self.agents.get_mut(agent_id)?;
        session.pending_prompts.retain(|req| req.id != request_id);
        Some(session.clone())
    }

    /// Stores fetched Hermes profile records for `agent_id`.
    pub fn set_profiles(
        &mut self,
        agent_id: &str,
        profiles: Vec<ProfileInfo>,
    ) -> Option<AgentSessionView> {
        let session = self.agents.get_mut(agent_id)?;
        session.profiles = profiles;
        Some(session.clone())
    }

    /// Stores fetched Hermes subagent records for `agent_id`.
    pub fn set_subagents(
        &mut self,
        agent_id: &str,
        subagents: Vec<SubagentInfo>,
    ) -> Option<AgentSessionView> {
        let session = self.agents.get_mut(agent_id)?;
        session.subagents = subagents;
        Some(session.clone())
    }

    /// Records an isolated Plane B error and optionally marks the failing agent disconnected.
    pub fn record_error(
        &mut self,
        agent_id: Option<&str>,
        message: impl Into<String>,
        mark_disconnected: bool,
    ) -> CoreEvent {
        let message = message.into();
        self.last_error = Some(message.clone());
        if let Some(id) = agent_id {
            if let Some(session) = self.agents.get_mut(id) {
                session.last_error = Some(message.clone());
                if mark_disconnected {
                    session.connected = false;
                }
            }
        }
        CoreEvent::AgentError {
            agent_id: agent_id.map(str::to_string),
            message,
        }
    }

    /// Pure reducer applying a single [`GatewayEvent`] for `agent_id` strictly within Plane B.
    pub fn apply_hermes_event(&mut self, agent_id: &str, event: GatewayEvent) -> Vec<CoreEvent> {
        let session = self
            .agents
            .entry(agent_id.to_string())
            .or_insert_with(|| AgentSessionView {
                agent_id: agent_id.to_string(),
                display_name: agent_id.to_string(),
                base_http_url: String::new(),
                profile: None,
                role_tag: None,
                enabled: true,
                connected: false,
                session_id: None,
                server_version: None,
                active_run_id: None,
                run_status: None,
                streaming_thinking: String::new(),
                streaming_text: String::new(),
                tool_events: Vec::new(),
                pending_prompts: Vec::new(),
                profiles: Vec::new(),
                subagents: Vec::new(),
                last_error: None,
            });

        match event {
            GatewayEvent::Ready(payload) => {
                session.connected = true;
                session.last_error = None;
                if payload.session_id.is_some() {
                    session.session_id = payload.session_id;
                }
                if payload.server_version.is_some() {
                    session.server_version = payload.server_version;
                }
                if payload.profile.is_some() {
                    session.profile = payload.profile;
                }
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::ThinkingDelta {
                run_id,
                session_id,
                text,
            } => {
                if run_id.is_some() {
                    session.active_run_id = run_id;
                }
                if session_id.is_some() {
                    session.session_id = session_id;
                }
                session.streaming_thinking.push_str(&text);
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::MessageDelta {
                run_id,
                session_id,
                text,
            } => {
                if run_id.is_some() {
                    session.active_run_id = run_id;
                }
                if session_id.is_some() {
                    session.session_id = session_id;
                }
                session.streaming_text.push_str(&text);
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::ToolCall {
                run_id,
                call_id,
                name,
                arguments,
            } => {
                if run_id.is_some() {
                    session.active_run_id = run_id;
                }
                if let Some(existing) = session
                    .tool_events
                    .iter_mut()
                    .find(|item| !call_id.is_empty() && item.call_id == call_id)
                {
                    existing.name = name;
                    existing.arguments = arguments;
                } else {
                    session.tool_events.push(AgentToolEventView {
                        call_id,
                        name,
                        arguments,
                        output: None,
                        is_error: false,
                        completed: false,
                    });
                }
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::ToolResult {
                run_id,
                call_id,
                name,
                output,
                is_error,
            } => {
                if run_id.is_some() {
                    session.active_run_id = run_id;
                }
                if let Some(existing) = session
                    .tool_events
                    .iter_mut()
                    .find(|item| !call_id.is_empty() && item.call_id == call_id)
                {
                    existing.output = Some(output);
                    existing.is_error = is_error;
                    existing.completed = true;
                } else {
                    session.tool_events.push(AgentToolEventView {
                        call_id,
                        name,
                        arguments: serde_json::Value::Null,
                        output: Some(output),
                        is_error,
                        completed: true,
                    });
                }
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::RunStatus {
                run_id,
                status,
                detail,
            } => {
                if !run_id.is_empty() {
                    session.active_run_id = Some(run_id);
                }
                if status.eq_ignore_ascii_case("failed") {
                    if let Some(msg) = detail.clone() {
                        session.last_error = Some(msg.clone());
                        self.last_error = Some(msg);
                    }
                }
                session.run_status = Some(status);
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::ServerRequest(request) => {
                session.pending_prompts.retain(|req| req.id != request.id);
                session.pending_prompts.push(request.clone());
                vec![
                    CoreEvent::AgentPromptReceived {
                        agent_id: agent_id.to_string(),
                        request,
                    },
                    CoreEvent::AgentPlaneUpdated {
                        session: Box::new(session.clone()),
                    },
                ]
            }
            GatewayEvent::RequestCancelled { request_id, .. } => {
                session.pending_prompts.retain(|req| req.id != request_id);
                vec![CoreEvent::AgentPlaneUpdated {
                    session: Box::new(session.clone()),
                }]
            }
            GatewayEvent::RawNotification { .. } => Vec::new(),
        }
    }

    /// Number of Plane B Hermes agents currently connected.
    pub fn connected_count(&self) -> usize {
        self.agents.values().filter(|s| s.connected).count()
    }

    /// Total number of registered Plane B Hermes agents.
    pub fn total_count(&self) -> usize {
        self.agents.len()
    }

    /// Returns all registered agent session views in deterministic ID order.
    pub fn views(&self) -> Vec<AgentSessionView> {
        self.agents.values().cloned().collect()
    }

    /// Returns the most recent Plane B error message, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

fn new_agent_view(endpoint: &AgentEndpoint) -> AgentSessionView {
    AgentSessionView {
        agent_id: endpoint.id.clone(),
        display_name: endpoint.display_name.clone(),
        base_http_url: endpoint.base_http_url.clone(),
        profile: endpoint.profile.clone(),
        role_tag: endpoint.role_tag.clone(),
        enabled: endpoint.enabled,
        connected: false,
        session_id: None,
        server_version: None,
        active_run_id: None,
        run_status: None,
        streaming_thinking: String::new(),
        streaming_text: String::new(),
        tool_events: Vec::new(),
        pending_prompts: Vec::new(),
        profiles: Vec::new(),
        subagents: Vec::new(),
        last_error: None,
    }
}
