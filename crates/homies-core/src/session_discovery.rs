//! Cross-surface 1:1 session discovery across `stored`/`live` scopes and profiles.

use std::collections::{HashMap, HashSet};

use homies_hermes::{GatewayConnection, ProfileInfo, SessionListRow};

/// One discovered 1:1 session row paired with the profile it was queried under.
#[derive(Debug, Clone, PartialEq)]
pub struct DiscoveredSession {
    /// Merged `session.list` row keyed by its durable session id.
    pub row: SessionListRow,
    /// Gateway profile this session belongs to, when known.
    pub profile: Option<String>,
    /// Ephemeral runtime id the gateway used before the durable id existed, when it differs.
    pub runtime_session_id: Option<String>,
}

/// Return the canonical durable session id (`resolved_id` if non-empty, else `effective_id`).
pub fn durable_session_id(row: &SessionListRow) -> String {
    row.resolved_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| row.effective_id().trim())
        .to_string()
}

/// Return the gateway-provided session title (`title`, falling back to `root_title`), or empty.
pub fn resolve_session_title(row: &SessionListRow) -> String {
    let primary = row.title.trim();
    if !primary.is_empty() {
        return row.title.clone();
    }
    row.root_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_default()
}

/// Union `stored` and `live` session batches across profiles by durable session id.
pub fn merge_discovered_sessions(
    batches: Vec<(Option<String>, Vec<SessionListRow>, Vec<SessionListRow>)>,
) -> Vec<DiscoveredSession> {
    let mut index_by_id: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<DiscoveredSession> = Vec::new();

    for (profile, stored, live) in batches {
        for mut row in stored.into_iter().chain(live) {
            let sid = durable_session_id(&row);
            if sid.is_empty() {
                continue;
            }
            let raw_sid = row.effective_id().trim().to_string();
            // Keep the gateway's runtime `session_id` intact: the durable id is derived by
            // `durable_session_id`, and the ingestion pass needs the runtime id to promote a
            // staged `dm:<alias>:<runtime_id>` chat onto its durable key.
            if row.session_id.trim().is_empty() {
                row.session_id = sid.clone();
            }
            if let Some(&pos) = index_by_id.get(&sid) {
                let existing = &mut out[pos];
                existing.row.running |= row.running;
                if existing.row.title.trim().is_empty() && !row.title.trim().is_empty() {
                    existing.row.title = row.title;
                }
                if existing
                    .row
                    .root_title
                    .as_deref()
                    .is_none_or(|t| t.trim().is_empty())
                    && row
                        .root_title
                        .as_deref()
                        .is_some_and(|t| !t.trim().is_empty())
                {
                    existing.row.root_title = row.root_title;
                }
                if existing
                    .row
                    .preview
                    .as_deref()
                    .is_none_or(|p| p.trim().is_empty())
                    && row.preview.as_deref().is_some_and(|p| !p.trim().is_empty())
                {
                    existing.row.preview = row.preview;
                }
                if existing.row.model.is_none() {
                    existing.row.model = row.model;
                }
                if existing.row.source.is_none() {
                    existing.row.source = row.source;
                }
                existing.row.message_count = existing.row.message_count.max(row.message_count);
                existing.row.started_at = match (existing.row.started_at, row.started_at) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                if existing.profile.is_none() && profile.is_some() {
                    existing.profile = profile.clone();
                }
                if existing.runtime_session_id.is_none() && !raw_sid.is_empty() && raw_sid != sid {
                    existing.runtime_session_id = Some(raw_sid.clone());
                }
            } else {
                let runtime = (!raw_sid.is_empty() && raw_sid != sid).then(|| raw_sid.clone());
                index_by_id.insert(sid, out.len());
                out.push(DiscoveredSession {
                    row,
                    profile: profile.clone(),
                    runtime_session_id: runtime,
                });
            }
        }
    }
    out
}

/// Fetch `session.list` across `stored` and `live` scopes for each gateway profile.
pub async fn discover_gateway_sessions(
    ws: &GatewayConnection,
    profiles: &[ProfileInfo],
    include_hidden: bool,
) -> Vec<DiscoveredSession> {
    let mut seen = HashSet::new();
    let mut targets: Vec<Option<String>> = Vec::new();
    for p in profiles {
        let name = p.name.trim();
        if !name.is_empty() && seen.insert(name.to_string()) {
            targets.push(Some(name.to_string()));
        }
    }
    if targets.is_empty() {
        targets.push(None);
    }

    let mut batches = Vec::with_capacity(targets.len());
    for profile in targets {
        let prof_ref = profile.as_deref();
        let stored = if ws.is_session_authority() {
            ws.sessions_list("stored", 200, include_hidden, prof_ref)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let live = ws
            .sessions_list("live", 100, include_hidden, prof_ref)
            .await
            .unwrap_or_default();
        batches.push((profile, stored, live));
    }

    merge_discovered_sessions(batches)
}

#[cfg(test)]
#[path = "session_discovery_test.rs"]
mod tests;
