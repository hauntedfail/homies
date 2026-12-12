//! In-memory domain state and snapshot builder for the unified multi-gateway Conduit console.

use std::collections::{BTreeMap, HashMap};

use homies_hermes::{
    ConduitLink, FleetRegistry, GatewayModelProvider, GroupsStateResult, ProfileInfo, Room,
    RoomApprovalItem, RoomCopy, RoomDraft, RoomInvite, RuntimeDescription, SessionListRow,
    SubagentInfo,
};

use crate::direct_waiting::collect_direct_waiting;
use crate::dto_views::{
    AppStateSnapshot, ConversationKind, FleetHealth, GatewayView, GroupCreationProgress,
    ToolEventView, UnifiedConversationSummary, UnifiedMessage, WaitingItemView,
};
use crate::room_aggregator::{aggregate_rooms, GatewayRawSnapshot, UnifiedRoomState};
pub(crate) use crate::state_views::build_gateway_view;
use crate::store::ConversationPref;
use crate::store_intents::OutboundIntent;

#[derive(Debug, Clone)]
pub struct DirectChatRecord {
    pub conversation_id: String,
    pub gateway_id: String,
    pub session_id: String,
    pub runtime_session_id: Option<String>,
    pub title: String,
    pub profile: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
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
    /// Raw server rows already paged in from the transcript tail (offset for older pages).
    pub history_offset: u32,
    /// The I/O alias changed; the next refresh must resume the session through it.
    pub needs_resubscribe: bool,
    /// The run whose live stream this chat follows, when the gateway names one.
    pub run_id: Option<String>,
    /// The last run this chat already sealed; late deltas for it are ignored.
    pub last_completed_run: Option<String>,
}

impl DirectChatRecord {
    pub fn new(conversation_id: &str, gateway_id: &str, session_id: &str, title: &str) -> Self {
        Self {
            conversation_id: conversation_id.to_string(),
            gateway_id: gateway_id.to_string(),
            session_id: session_id.to_string(),
            runtime_session_id: None,
            title: title.to_string(),
            profile: None,
            model: None,
            provider: None,
            reasoning_effort: None,
            running: false,
            updated_at: 0,
            last_preview: None,
            messages: Vec::new(),
            has_more: false,
            execution_generation: 0,
            streaming_thinking: String::new(),
            streaming_text: String::new(),
            tool_events: Vec::new(),
            history_offset: 0,
            needs_resubscribe: false,
            run_id: None,
            last_completed_run: None,
        }
    }

    /// A delta may only move a turn that is still open; one for a run this chat
    /// already sealed is late (or a replay) and must not revive the indicator.
    pub fn accepts_live_run(&self, run_id: Option<&str>) -> bool {
        if let (Some(run), Some(done)) = (run_id, self.last_completed_run.as_deref()) {
            return run != done;
        }
        self.running
    }
}

#[derive(Debug, Clone, Default)]
pub struct GatewayRuntimeState {
    pub endpoint_id: String,
    pub connected: bool,
    pub connecting: bool,
    /// Hermes backend identity from `runtime.describe`; `None` until a live describe succeeds.
    pub instance_id: Option<String>,
    /// Last identity this endpoint reported, retained while the endpoint is offline so aliases
    /// (`localhost` and a remote Conduit URL) still collapse to one Hermes across restarts.
    pub last_known_instance_id: Option<String>,
    pub profile_id: Option<String>,
    pub authority_epoch: Option<i64>,
    /// The connection is the session authority (canonical writer for prompt/config calls).
    pub session_authority: bool,
    /// The endpoint is on this machine, so it can read files from the local media cache.
    pub loopback: bool,
    pub server_version: Option<String>,
    pub authenticated_user: Option<String>,
    pub authority_gateway_id: Option<String>,
    pub conduit_plugin_available: bool,
    pub rooms_supported: bool,
    pub rooms_setup_ready: bool,
    pub identity_words: Vec<String>,
    pub profiles: Vec<ProfileInfo>,
    pub profile_avatars: BTreeMap<String, String>,
    pub model_providers: Vec<GatewayModelProvider>,
    pub current_model: Option<String>,
    pub current_provider: Option<String>,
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

impl GatewayRuntimeState {
    /// Record the backend identity a gateway reported through `runtime.describe`.
    pub fn apply_runtime_description(&mut self, desc: &RuntimeDescription) {
        if let Some(instance) = desc.instance() {
            self.instance_id = Some(instance.to_string());
            self.last_known_instance_id = Some(instance.to_string());
            self.profile_id = desc.profile().map(str::to_string);
            self.authority_epoch = Some(desc.authority_epoch);
        }
    }
}

pub struct AppState {
    pub locked: bool,
    pub salvaged_from_corruption: bool,
    pub gateways: BTreeMap<String, GatewayRuntimeState>,
    pub direct_chats: HashMap<String, DirectChatRecord>,
    /// Alias-keyed conversation ids (`dm:{alias}:{sid}`) mapped to their canonical id.
    pub direct_aliases: HashMap<String, String>,
    pub rooms: Vec<UnifiedRoomState>,
    pub room_messages: HashMap<String, Vec<UnifiedMessage>>,
    pub room_cursors: HashMap<String, i64>,
    pub prefs: HashMap<String, ConversationPref>,
    pub drafts_text: HashMap<String, String>,
    /// Non-terminal outbound intents hydrated from `LocalIndexStore`.
    pub open_intents: HashMap<String, OutboundIntent>,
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
            direct_aliases: HashMap::new(),
            rooms: Vec::new(),
            room_messages: HashMap::new(),
            room_cursors: HashMap::new(),
            prefs: HashMap::new(),
            drafts_text: HashMap::new(),
            open_intents: HashMap::new(),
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
        for item in &mut room_waiting {
            if let Some(cid) = item.conversation_id.take() {
                item.conversation_id = Some(self.resolve_direct_id(&cid));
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
                provider: chat.provider.clone(),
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
                provider: None,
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
