//! Gateway view projection helpers for `AppState`.

use homies_hermes::AgentEndpoint;

use crate::dto_views::{
    ConversationKind, GatewayView, UnifiedConversationSummary, WaitingItemView,
};
use crate::state::GatewayRuntimeState;

pub(crate) fn build_gateway_view(
    ep: &AgentEndpoint,
    rt: Option<&GatewayRuntimeState>,
    conversations: &[UnifiedConversationSummary],
    waiting: &[WaitingItemView],
) -> GatewayView {
    let direct_chat_count = conversations
        .iter()
        .filter(|c| c.kind == ConversationKind::Direct && c.gateway_id == ep.id)
        .count();
    let group_count = conversations
        .iter()
        .filter(|c| {
            c.kind == ConversationKind::Group
                && c.participating_gateway_ids.iter().any(|id| id == &ep.id)
        })
        .count();
    let waiting_count = waiting.iter().filter(|w| w.gateway_id == ep.id).count();

    GatewayView {
        gateway_id: ep.id.clone(),
        instance_id: rt.and_then(|g| {
            g.instance_id
                .clone()
                .or_else(|| g.last_known_instance_id.clone())
        }),
        display_name: ep.display_name.clone(),
        base_http_url: ep.base_http_url.clone(),
        auth_mode: ep.auth_mode,
        username: ep.username.clone(),
        role_tag: ep.role_tag.clone(),
        accent_color: ep.accent_color.clone(),
        cf_access_client_id: ep.cf_access_client_id.clone(),
        enabled: ep.enabled,
        connected: rt.is_some_and(|g| g.connected),
        connecting: rt.is_some_and(|g| g.connecting),
        server_version: rt.and_then(|g| g.server_version.clone()),
        authenticated_user: rt.and_then(|g| g.authenticated_user.clone()),
        authority_gateway_id: rt.and_then(|g| g.authority_gateway_id.clone()),
        conduit_plugin_available: rt.is_some_and(|g| g.conduit_plugin_available),
        rooms_supported: rt.is_some_and(|g| g.rooms_supported),
        rooms_setup_ready: rt.is_some_and(|g| g.rooms_setup_ready),
        identity_words: rt.map(|g| g.identity_words.clone()).unwrap_or_default(),
        profiles: rt.map(|g| g.profiles.clone()).unwrap_or_default(),
        profile_avatars: rt.map(|g| g.profile_avatars.clone()).unwrap_or_default(),
        model_providers: rt.map(|g| g.model_providers.clone()).unwrap_or_default(),
        current_model: rt.and_then(|g| g.current_model.clone()),
        current_provider: rt.and_then(|g| g.current_provider.clone()),
        seatable_profiles: rt.map(|g| g.seatable_profiles.clone()).unwrap_or_default(),
        links: rt.map(|g| g.links.clone()).unwrap_or_default(),
        direct_chat_count,
        group_count,
        waiting_count,
        last_error: rt.and_then(|g| g.last_error.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gateway_view_defaults_to_empty_avatars_for_older_snapshots() {
        let ep = AgentEndpoint::new("gateway", "Gateway", "http://localhost");
        let view = build_gateway_view(&ep, None, &[], &[]);
        assert!(view.profile_avatars.is_empty());
        let mut stored = serde_json::to_value(view).unwrap();
        stored.as_object_mut().unwrap().remove("profile_avatars");
        let restored: GatewayView = serde_json::from_value(stored).unwrap();
        assert!(restored.profile_avatars.is_empty());
        assert!(restored.instance_id.is_none());
    }

    #[test]
    fn gateway_view_exposes_live_identity() {
        let ep = AgentEndpoint::new("gateway", "Gateway", "http://localhost");
        let rt = GatewayRuntimeState {
            instance_id: Some("inst-1".into()),
            last_known_instance_id: Some("inst-old".into()),
            ..Default::default()
        };
        let view = build_gateway_view(&ep, Some(&rt), &[], &[]);
        assert_eq!(view.instance_id.as_deref(), Some("inst-1"));
    }

    #[test]
    fn gateway_view_exposes_last_known_identity_while_offline() {
        let ep = AgentEndpoint::new("gateway", "Gateway", "http://localhost");
        let rt = GatewayRuntimeState {
            last_known_instance_id: Some("inst-2".into()),
            ..Default::default()
        };
        let view = build_gateway_view(&ep, Some(&rt), &[], &[]);
        assert_eq!(view.instance_id.as_deref(), Some("inst-2"));
    }
}
