//! Typed DTOs for Hermes `session.list` and `model.options` responses.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Session list row returned by canonical `session.list`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionListRow {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub started_at: Option<f64>,
    #[serde(default)]
    pub message_count: u64,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub resolved_id: Option<String>,
    #[serde(default)]
    pub root_title: Option<String>,
}

impl SessionListRow {
    /// Returns the non-empty stored or runtime identifier returned by either canonical or legacy gateways.
    pub fn effective_id(&self) -> &str {
        if !self.session_id.is_empty() {
            &self.session_id
        } else {
            &self.id
        }
    }
}

/// Model capability flags exposed by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapability {
    #[serde(default)]
    pub reasoning: bool,
    #[serde(default)]
    pub fast: bool,
}

/// Provider catalog row returned by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayModelProvider {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_current: bool,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub capabilities: HashMap<String, ModelCapability>,
}

/// Live model & provider catalog returned by Hermes `model.options`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GatewayModelOptions {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub providers: Vec<GatewayModelProvider>,
}
