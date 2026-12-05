//! Multi-agent Hermes fleet registry and endpoint URL derivation.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{HermesError, Result};

const SOCKET_TICKET_PATH: &str = "/api/webapp/socket-ticket";
const GATEWAY_WS_PATH: &str = "/api/ws";

fn default_enabled() -> bool {
    true
}

/// Configuration for a single Hermes Agent gateway endpoint.
///
/// Raw session tokens are intentionally omitted; credentials belong in the OS
/// keystore and are supplied only at connection time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentEndpoint {
    pub id: String,
    pub display_name: String,
    pub base_http_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_tag: Option<String>,
}

impl AgentEndpoint {
    /// Create a new enabled endpoint without profile or role metadata.
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        base_http_url: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            base_http_url: base_http_url.into(),
            profile: None,
            enabled: true,
            role_tag: None,
        }
    }

    /// Attach an optional Hermes profile name to this endpoint.
    pub fn with_profile(mut self, profile: impl Into<String>) -> Self {
        self.profile = Some(profile.into());
        self
    }

    /// Attach an optional role tag (for example, coordinator or researcher).
    pub fn with_role_tag(mut self, role_tag: impl Into<String>) -> Self {
        self.role_tag = Some(role_tag.into());
        self
    }

    /// Set whether this endpoint is active in the fleet.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Validate endpoint identifiers and base HTTP(S) URL.
    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(HermesError::InvalidEndpoint(
                "endpoint id must not be empty".to_string(),
            ));
        }
        if self.display_name.trim().is_empty() {
            return Err(HermesError::InvalidEndpoint(
                "endpoint display_name must not be empty".to_string(),
            ));
        }
        let _ = self.parse_base_url()?;
        Ok(())
    }

    /// Derive the HTTP ticket-minting URL:
    /// `<base_http_url>/api/webapp/socket-ticket?socket=gateway` (plus `&profile=<p>` if set).
    pub fn ticket_url(&self) -> Result<Url> {
        let mut url = self.parse_base_url()?;
        let base_path = url.path().trim_end_matches('/');
        let joined_path = if base_path.is_empty() {
            SOCKET_TICKET_PATH.to_string()
        } else {
            format!("{base_path}{SOCKET_TICKET_PATH}")
        };
        url.set_path(&joined_path);
        url.set_fragment(None);
        {
            let mut query = url.query_pairs_mut();
            query.clear();
            query.append_pair("socket", "gateway");
            if let Some(profile) = self.profile.as_deref().map(str::trim) {
                if !profile.is_empty() {
                    query.append_pair("profile", profile);
                }
            }
        }
        Ok(url)
    }

    /// Derive the gateway WebSocket URL (`http` -> `ws`, `https` -> `wss`, path `/api/ws`).
    pub fn ws_url(&self) -> Result<Url> {
        let mut url = self.parse_base_url()?;
        let target_scheme = match url.scheme() {
            "http" => "ws",
            "https" => "wss",
            other => {
                return Err(HermesError::InvalidEndpoint(format!(
                    "unsupported scheme '{other}'; expected http or https"
                )));
            }
        };
        url.set_scheme(target_scheme).map_err(|()| {
            HermesError::InvalidEndpoint("failed to convert URL scheme to WebSocket".to_string())
        })?;
        let base_path = url.path().trim_end_matches('/');
        let joined_path = if base_path.is_empty() {
            GATEWAY_WS_PATH.to_string()
        } else {
            format!("{base_path}{GATEWAY_WS_PATH}")
        };
        url.set_path(&joined_path);
        url.set_query(None);
        url.set_fragment(None);
        Ok(url)
    }

    fn parse_base_url(&self) -> Result<Url> {
        let trimmed = self.base_http_url.trim();
        if trimmed.is_empty() {
            return Err(HermesError::InvalidEndpoint(
                "base_http_url must not be empty".to_string(),
            ));
        }
        let url = Url::parse(trimmed).map_err(|err| {
            HermesError::InvalidEndpoint(format!("malformed base_http_url '{trimmed}': {err}"))
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(HermesError::InvalidEndpoint(format!(
                "unsupported scheme '{}'; expected http or https",
                url.scheme()
            )));
        }
        if url.host_str().is_none() {
            return Err(HermesError::InvalidEndpoint(
                "base_http_url must include a host".to_string(),
            ));
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(HermesError::InvalidEndpoint(
                "base_http_url must not embed credentials".to_string(),
            ));
        }
        Ok(url)
    }
}

/// Serializable registry managing multiple Hermes Agent fleet endpoints.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetRegistry {
    #[serde(default)]
    endpoints: Vec<AgentEndpoint>,
}

impl FleetRegistry {
    /// Create an empty fleet registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new validated endpoint, rejecting duplicate IDs.
    pub fn add(&mut self, endpoint: AgentEndpoint) -> Result<()> {
        endpoint.validate()?;
        if self.endpoints.iter().any(|item| item.id == endpoint.id) {
            return Err(HermesError::InvalidEndpoint(format!(
                "duplicate endpoint id '{}'",
                endpoint.id
            )));
        }
        self.endpoints.push(endpoint);
        Ok(())
    }

    /// Replace an existing endpoint matching `endpoint.id`.
    pub fn update(&mut self, endpoint: AgentEndpoint) -> Result<()> {
        endpoint.validate()?;
        let slot = self
            .endpoints
            .iter_mut()
            .find(|item| item.id == endpoint.id)
            .ok_or_else(|| {
                HermesError::InvalidEndpoint(format!("endpoint id '{}' not found", endpoint.id))
            })?;
        *slot = endpoint;
        Ok(())
    }

    /// Insert an endpoint if new, or update it in place if its ID already exists.
    pub fn upsert(&mut self, endpoint: AgentEndpoint) -> Result<()> {
        endpoint.validate()?;
        if let Some(slot) = self.endpoints.iter_mut().find(|item| item.id == endpoint.id) {
            *slot = endpoint;
        } else {
            self.endpoints.push(endpoint);
        }
        Ok(())
    }

    /// Remove and return the endpoint with the given ID, if present.
    pub fn remove(&mut self, id: &str) -> Option<AgentEndpoint> {
        let pos = self.endpoints.iter().position(|item| item.id == id)?;
        Some(self.endpoints.remove(pos))
    }

    /// Look up an endpoint by ID.
    pub fn find(&self, id: &str) -> Option<&AgentEndpoint> {
        self.endpoints.iter().find(|item| item.id == id)
    }

    /// Return all registered endpoints in insertion order.
    pub fn list(&self) -> &[AgentEndpoint] {
        &self.endpoints
    }

    /// Return references to all currently enabled endpoints.
    pub fn enabled_endpoints(&self) -> Vec<&AgentEndpoint> {
        self.endpoints.iter().filter(|item| item.enabled).collect()
    }

    /// Return the total number of registered endpoints.
    pub fn len(&self) -> usize {
        self.endpoints.len()
    }

    /// Return true when no endpoints are registered.
    pub fn is_empty(&self) -> bool {
        self.endpoints.is_empty()
    }

    /// Serialize the registry to pretty-printed JSON (never contains raw tokens).
    pub fn to_json(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map_err(|err| HermesError::Protocol(format!("failed to serialize registry: {err}")))
    }

    /// Deserialize and validate a fleet registry from JSON.
    pub fn from_json(raw: &str) -> Result<Self> {
        let parsed: Self = serde_json::from_str(raw)
            .map_err(|err| HermesError::Protocol(format!("failed to parse registry JSON: {err}")))?;
        let mut seen = HashSet::with_capacity(parsed.endpoints.len());
        for endpoint in &parsed.endpoints {
            endpoint.validate()?;
            if !seen.insert(endpoint.id.clone()) {
                return Err(HermesError::InvalidEndpoint(format!(
                    "duplicate endpoint id '{}' in registry JSON",
                    endpoint.id
                )));
            }
        }
        Ok(parsed)
    }
}
