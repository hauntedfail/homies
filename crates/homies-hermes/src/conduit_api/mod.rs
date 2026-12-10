//! Typed HTTP wrappers for the `conduit_push` Hermes plugin API.
//!
//! One client type, one endpoint family per module: outbound call signalling,
//! transcript and waiting-state reads, and room membership. Each module adds
//! its own `impl GatewayHttpClient` block.

mod calls;
pub mod identity;
mod messaging;
mod rooms;

const BASE: &str = "/api/plugins/conduit_push";

fn profile_query(key: &str, profile: Option<&str>) -> Vec<(String, String)> {
    profile
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| vec![(key.to_string(), p.to_string())])
        .unwrap_or_default()
}

fn query_refs(pairs: &[(String, String)]) -> Vec<(&str, &str)> {
    pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect()
}
