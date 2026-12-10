//! Typed DTOs for Hermes `groups.*` hosted-room RPCs and Conduit room logs.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Input member specification for `groups.create`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomMemberInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
}

/// Member entry returned inside `Room`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomMember {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Hosted room record returned by `groups.list`, `groups.create`, `groups.state`, and `groups.rename`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub room_id: String,
    pub name: String,
    #[serde(default)]
    pub members: Vec<RoomMember>,
    #[serde(default)]
    pub authority_gateway_id: String,
    #[serde(default)]
    pub authority_epoch: i64,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub created_at: f64,
    #[serde(default)]
    pub updated_at: f64,
    #[serde(default)]
    pub idempotent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disbanded_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_seq: Option<i64>,
}

/// Event actor metadata inside `RoomEvent`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomActor {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Monotonic log event returned by `groups.log`, `groups.send`, and `/rooms/copies/log`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomEvent {
    pub room_id: String,
    pub seq: i64,
    pub event_id: String,
    pub kind: String,
    #[serde(default)]
    pub actor: RoomActor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authority_epoch: Option<i64>,
    #[serde(default)]
    pub payload: Value,
    #[serde(default)]
    pub created_at: f64,
    #[serde(default)]
    pub idempotent: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<Value>,
}

/// Authority identification embedded in `groups.log` and `/rooms/copies/log`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomAuthority {
    #[serde(default)]
    pub gateway_id: String,
    #[serde(default)]
    pub epoch: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomMemberActivity {
    pub member_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerRouteStatus {
    pub room_id: String,
    pub member_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomDriverStatus {
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub working: bool,
    #[serde(default)]
    pub blocked: bool,
    #[serde(default)]
    pub counts: HashMap<String, i64>,
    #[serde(default)]
    pub pending_actions: Vec<Value>,
    #[serde(default)]
    pub member_activity: Vec<RoomMemberActivity>,
    #[serde(default)]
    pub peer_routes: Vec<PeerRouteStatus>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsCapabilitiesResult {
    #[serde(default)]
    pub protocol_version: i64,
    #[serde(default)]
    pub driver: bool,
    #[serde(default)]
    pub persistent_process: bool,
    #[serde(default)]
    pub authority_gateway_id: String,
    #[serde(default)]
    pub room_link: Value,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub max_log_limit: i64,
    #[serde(default)]
    pub seatable_profiles: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsListResult {
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub next_offset: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsStateResult {
    pub room: Room,
    #[serde(default)]
    pub driver_status: Option<RoomDriverStatus>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsLogResult {
    #[serde(default)]
    pub events: Vec<RoomEvent>,
    #[serde(default)]
    pub cursor: i64,
    #[serde(default)]
    pub latest_seq: i64,
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub authority: RoomAuthority,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GroupsSendResult {
    pub event: RoomEvent,
    #[serde(default)]
    pub client_event_id: Option<String>,
    #[serde(default)]
    pub accepted: bool,
    #[serde(default)]
    pub driver_started: bool,
}
