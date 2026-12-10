//! In-memory domain state and snapshot builder for the unified multi-gateway Conduit console.

use std::collections::{BTreeMap, HashMap};

use homies_hermes::{
    AgentEndpoint, ConduitLink, FleetRegistry, GroupsStateResult, ProfileInfo, Room,
    RoomApprovalItem, RoomCopy, RoomDraft, RoomInvite, SessionListRow, SubagentInfo,
};

use crate::dto_views::{
    AppStateSnapshot, ConversationKind, FleetHealth, GatewayView, GroupCreationProgress,
    ToolEventView, UnifiedConversationSummary, UnifiedMessage, WaitingItemView,
};
use crate::room_aggregator::{aggregate_rooms, GatewayRawSnapshot, UnifiedRoomState};
use crate::room_waiting::collect_direct_waiting;
use crate::store::ConversationPref;

#[derive(Debug, Clone)]
pub struct DirectChatRecord {
    pub conversation_id: String,
    pub gateway_id: String,
    pub session_id: String,
    pub runtime_session_id: Option<String>,
    pub title: String,
    pub profile: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub running: bool,
    pub updated_at: i64,
    pub last_preview: Option<String>,
    pub messages: Vec<UnifiedMessage>,
    pub has_more: bool,
    pub execution_generation: i64,
    pub streaming_thinking: String,
    pub streaming_text: String,
    pub tool_events: Vec<ToolEventView>,
}

#[derive(Debug, Clone, Default)]
pub struct GatewayRuntimeState {
    pub endpoint_id: String,
    pub connected: bool,
    pub connecting: bool,
    pub server_version: Option<String>,
    pub authenticated_user: Option<String>,
    pub authority_gateway_id: Option<String>,
    pub conduit_plugin_available: bool,
    pub rooms_supported: bool,
    pub rooms_setup_ready: bool,
    pub identity_words: Vec<String>,
    pub profiles: Vec<ProfileInfo>,
    pub seatable_profiles: Vec<String>,
    pub links: Vec<ConduitLink>,
    pub sessions: Vec<SessionListRow>,
    pub hosted_rooms: Vec<Room>,
    pub room_states: HashMap<String, GroupsStateResult>,
    pub drafts: Vec<RoomDraft>,
    pub copies: Vec<RoomCopy>,
    pub copy_authorities: HashMap<String, String>,
    pub invites: Vec<RoomInvite>,
    pub room_approvals: Vec<RoomApprovalItem>,
    pub waiting_raw: Option<homies_hermes::WaitingResponse>,
    pub subagents: Vec<SubagentInfo>,
    pub last_error: Option<String>,
}

pub struct AppState {
    pub locked: bool,
    pub salvaged_from_corruption: bool,
    pub gateways: BTreeMap<String, GatewayRuntimeState>,
    pub direct_chats: HashMap<String, DirectChatRecord>,
    pub rooms: Vec<UnifiedRoomState>,
    pub room_messages: HashMap<String, Vec<UnifiedMessage>>,
    pub room_cursors: HashMap<String, i64>,
    pub prefs: HashMap<String, ConversationPref>,
    pub drafts_text: HashMap<String, String>,
    pub open_conversation_id: Option<String>,
    pub waiting_items: Vec<WaitingItemView>,
    pub group_creation: GroupCreationProgress,
}

impl AppState {
    pub fn new(salvaged_from_corruption: bool) -> Self {
        Self {
            locked: false,
            salvaged_from_corruption,
            gateways: BTreeMap::new(),
            direct_chats: HashMap::new(),
            rooms: Vec::new(),
            room_messages: HashMap::new(),
            room_cursors: HashMap::new(),
            prefs: HashMap::new(),
            drafts_text: HashMap::new(),
            open_conversation_id: None,
            waiting_items: Vec::new(),
            group_creation: GroupCreationProgress::default(),
        }
    }

    pub fn recompute_unified_rooms(&mut self, fleet: &FleetRegistry) {
        let snapshots: Vec<GatewayRawSnapshot> = fleet
            .list()
            .iter()
            .map(|ep| {
                let st = self.gateways.get(&ep.id);
                GatewayRawSnapshot {
                    gateway_id: ep.id.clone(),
                    display_name: ep.display_name.clone(),
                    authority_gateway_id: st.and_then(|g| g.authority_gateway_id.clone()),
                    identity_words: st.map(|g| g.identity_words.clone()).unwrap_or_default(),
                    links: st.map(|g| g.links.clone()).unwrap_or_default(),
                    profiles: st.map(|g| g.profiles.clone()).unwrap_or_default(),
                    hosted_rooms: st.map(|g| g.hosted_rooms.clone()).unwrap_or_default(),
                    room_states: st.map(|g| g.room_states.clone()).unwrap_or_default(),
                    drafts: st.map(|g| g.drafts.clone()).unwrap_or_default(),
                    copies: st.map(|g| g.copies.clone()).unwrap_or_default(),
                    copy_authorities: st.map(|g| g.copy_authorities.clone()).unwrap_or_default(),
                    invites: st.map(|g| g.invites.clone()).unwrap_or_default(),
                    room_approvals: st.map(|g| g.room_approvals.clone()).unwrap_or_default(),
                }
            })
            .collect();

        let (rooms, mut room_waiting) = aggregate_rooms(&snapshots);
        self.rooms = rooms;

        for ep in fleet.list() {
            if let Some(gw) = self.gateways.get(&ep.id) {
                if let Some(wr) = &gw.waiting_raw {
                    collect_direct_waiting(ep, wr, &mut room_waiting);
                }
            }
        }
        self.waiting_items = room_waiting;
    }

    pub fn snapshot(&self, fleet: &FleetRegistry) -> AppStateSnapshot {
        let mut conversations = Vec::new();

        for chat in self.direct_chats.values() {
            let gw_label = fleet
                .find(&chat.gateway_id)
                .map(|e| e.display_name.clone())
                .unwrap_or_else(|| chat.gateway_id.clone());
            let pref = self.prefs.get(&chat.conversation_id);
            let wait_count = self
                .waiting_items
                .iter()
                .filter(|w| w.conversation_id.as_deref() == Some(&chat.conversation_id))
                .count() as u32;
            let preview = chat
                .last_preview
                .clone()
                .or_else(|| chat.messages.last().map(|m| m.text.clone()));

            conversations.push(UnifiedConversationSummary {
                id: chat.conversation_id.clone(),
                kind: ConversationKind::Direct,
                title: chat.title.clone(),
                gateway_id: chat.gateway_id.clone(),
                gateway_labels: vec![gw_label],
                participating_gateway_ids: vec![chat.gateway_id.clone()],
                profile: chat.profile.clone(),
                model: chat.model.clone(),
                reasoning_effort: chat.reasoning_effort.clone(),
                session_id: Some(chat.session_id.clone()),
                room_id: None,
                authority_gateway_id: None,
                transport: None,
                subject_mismatch_notice: None,
                is_own_fleet: true,
                member_count: 1,
                members: Vec::new(),
                working: chat.running || !chat.streaming_text.is_empty(),
                blocked: wait_count > 0,
                live_status_label: if chat.running {
                    Some("RUNNING".to_string())
                } else {
                    None
                },
                last_message_preview: preview,
                last_message_date: Some(chat.updated_at),
                unread_count: 0,
                waiting_count: wait_count,
                is_pinned: pref.is_some_and(|p| p.is_pinned),
                is_archived: pref.is_some_and(|p| p.is_archived),
                draft_text: self.drafts_text.get(&chat.conversation_id).cloned(),
                latest_seq: chat.messages.len() as i64,
            });
        }

        for room in &self.rooms {
            let conv_id = format!("room:{}", room.room_id);
            let pref = self.prefs.get(&conv_id);
            let wait_count = self
                .waiting_items
                .iter()
                .filter(|w| w.room_id.as_deref() == Some(&room.room_id))
                .count() as u32;
            let msgs = self.room_messages.get(&conv_id);
            let last_msg = msgs.and_then(|list| list.last());
            let preview = last_msg.map(|m| {
                if let Some(handle) = &m.sender_handle {
                    format!("@{handle}: {}", m.text)
                } else {
                    m.text.clone()
                }
            });

            conversations.push(UnifiedConversationSummary {
                id: conv_id.clone(),
                kind: ConversationKind::Group,
                title: room.name.clone(),
                gateway_id: room.primary_gateway_id.clone(),
                gateway_labels: room.gateway_labels.clone(),
                participating_gateway_ids: room.participating_gateway_ids.clone(),
                profile: None,
                model: None,
                reasoning_effort: None,
                session_id: None,
                room_id: Some(room.room_id.clone()),
                authority_gateway_id: room.authority_gateway_id.clone(),
                transport: Some(room.transport),
                subject_mismatch_notice: room.subject_mismatch_notice.clone(),
                is_own_fleet: room.is_own_fleet,
                member_count: room.members.len(),
                members: room.members.clone(),
                working: room.working,
                blocked: room.blocked || wait_count > 0,
                live_status_label: if room.working {
                    Some("WORKING".to_string())
                } else if wait_count > 0 {
                    Some("WAITING".to_string())
                } else {
                    None
                },
                last_message_preview: preview,
                last_message_date: Some(last_msg.map(|m| m.timestamp).unwrap_or(room.updated_at)),
                unread_count: 0,
                waiting_count: wait_count,
                is_pinned: pref.is_some_and(|p| p.is_pinned),
                is_archived: pref.is_some_and(|p| p.is_archived),
                draft_text: self.drafts_text.get(&conv_id).cloned(),
                latest_seq: room.latest_seq,
            });
        }

        conversations.sort_by(|a, b| {
            b.is_pinned
                .cmp(&a.is_pinned)
                .then_with(|| b.last_message_date.cmp(&a.last_message_date))
                .then_with(|| a.id.cmp(&b.id))
        });

        let gateways: Vec<GatewayView> = fleet
            .list()
            .iter()
            .map(|ep| {
                build_gateway_view(
                    ep,
                    self.gateways.get(&ep.id),
                    &conversations,
                    &self.waiting_items,
                )
            })
            .collect();

        let (open_messages, open_has_more, open_thinking, open_text, open_tools, open_subagents) =
            match self.open_conversation_id.as_deref() {
                Some(cid) if cid.starts_with("room:") => (
                    self.room_messages.get(cid).cloned().unwrap_or_default(),
                    false,
                    String::new(),
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                ),
                Some(cid) => {
                    if let Some(chat) = self.direct_chats.get(cid) {
                        let subagents = self
                            .gateways
                            .get(&chat.gateway_id)
                            .map(|g| g.subagents.clone())
                            .unwrap_or_default();
                        (
                            chat.messages.clone(),
                            chat.has_more,
                            chat.streaming_thinking.clone(),
                            chat.streaming_text.clone(),
                            chat.tool_events.clone(),
                            subagents,
                        )
                    } else {
                        (
                            Vec::new(),
                            false,
                            String::new(),
                            String::new(),
                            Vec::new(),
                            Vec::new(),
                        )
                    }
                }
                None => (
                    Vec::new(),
                    false,
                    String::new(),
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                ),
            };

        let last_error = gateways.iter().find_map(|g| g.last_error.clone());
        let health = FleetHealth {
            connected_gateways: gateways.iter().filter(|g| g.connected).count(),
            total_gateways: gateways.len(),
            active_groups: self.rooms.len(),
            pending_waiting: self.waiting_items.len(),
            last_error,
        };

        AppStateSnapshot {
            locked: self.locked,
            gateways,
            conversations,
            open_conversation_id: self.open_conversation_id.clone(),
            open_messages,
            open_has_more,
            open_streaming_thinking: open_thinking,
            open_streaming_text: open_text,
            open_tool_events: open_tools,
            open_subagents,
            waiting_items: self.waiting_items.clone(),
            group_creation: self.group_creation.clone(),
            health,
            salvaged_from_corruption: self.salvaged_from_corruption,
        }
    }
}

fn build_gateway_view(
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
        seatable_profiles: rt.map(|g| g.seatable_profiles.clone()).unwrap_or_default(),
        links: rt.map(|g| g.links.clone()).unwrap_or_default(),
        direct_chat_count,
        group_count,
        waiting_count,
        last_error: rt.and_then(|g| g.last_error.clone()),
    }
}

pub(crate) fn parse_history_row(
    conv_id: &str,
    seq: i64,
    row: &serde_json::Value,
) -> Option<UnifiedMessage> {
    use serde_json::Value;
    let role = row
        .get("role")
        .and_then(Value::as_str)
        .unwrap_or("assistant")
        .to_string();
    let text = row
        .get("text")
        .or_else(|| row.get("content"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if text.is_empty() {
        return None;
    }
    let id = row
        .get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| format!("hist:{conv_id}:{seq}"));
    let ts = row
        .get("timestamp")
        .or_else(|| row.get("created_at"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let is_outgoing = role == "user";
    Some(UnifiedMessage {
        id,
        conversation_id: conv_id.to_string(),
        seq,
        role: role.clone(),
        sender_name: if is_outgoing {
            "You".into()
        } else {
            "Hermes".into()
        },
        sender_handle: None,
        sender_gateway_label: None,
        is_outgoing,
        text,
        reasoning: row
            .get("reasoning")
            .and_then(Value::as_str)
            .map(str::to_string),
        tool_events: Vec::new(),
        timestamp: ts,
        thread_id: None,
        delivery_status: Some("delivered".to_string()),
        event_kind: format!("message.{role}"),
    })
}
