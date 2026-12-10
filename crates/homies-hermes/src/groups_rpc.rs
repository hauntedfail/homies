//! Typed `groups.*` JSON-RPC 2.0 client methods for Hermes hosted rooms.

use serde_json::{json, Map, Value};

use crate::client::GatewayConnection;
use crate::error::{HermesError, Result};
pub use crate::groups_types::{
    GroupsCapabilitiesResult, GroupsListResult, GroupsLogResult, GroupsSendResult,
    GroupsStateResult, PeerRouteStatus, Room, RoomActor, RoomAuthority, RoomDriverStatus,
    RoomEvent, RoomMember, RoomMemberActivity, RoomMemberInput,
};

fn with_optional_profile(mut obj: Map<String, Value>, profile: Option<&str>) -> Value {
    if let Some(p) = profile.map(str::trim).filter(|s| !s.is_empty()) {
        obj.insert("profile".to_string(), Value::String(p.to_string()));
    }
    Value::Object(obj)
}

impl GatewayConnection {
    pub async fn groups_capabilities(
        &self,
        profile: Option<&str>,
    ) -> Result<GroupsCapabilitiesResult> {
        let params = with_optional_profile(Map::new(), profile);
        let val = self.call_rpc("groups.capabilities", Some(params)).await?;
        serde_json::from_value(val).map_err(|err| {
            HermesError::Protocol(format!("invalid groups.capabilities result: {err}"))
        })
    }

    pub async fn groups_list(
        &self,
        include_disbanded: bool,
        limit: Option<u32>,
        offset: Option<u32>,
        profile: Option<&str>,
    ) -> Result<GroupsListResult> {
        let mut obj = Map::new();
        obj.insert(
            "include_disbanded".to_string(),
            Value::Bool(include_disbanded),
        );
        if let Some(l) = limit {
            obj.insert("limit".to_string(), Value::from(l));
        }
        if let Some(o) = offset {
            obj.insert("offset".to_string(), Value::from(o));
        }
        let val = self
            .call_rpc("groups.list", Some(with_optional_profile(obj, profile)))
            .await?;
        serde_json::from_value(val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.list result: {err}")))
    }

    pub async fn groups_create(
        &self,
        room_id: &str,
        name: &str,
        members: &[RoomMemberInput],
        profile: Option<&str>,
    ) -> Result<Room> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert("name".to_string(), Value::String(name.to_string()));
        obj.insert(
            "members".to_string(),
            serde_json::to_value(members)
                .map_err(|err| HermesError::Protocol(format!("invalid room members: {err}")))?,
        );
        let val = self
            .call_rpc("groups.create", Some(with_optional_profile(obj, profile)))
            .await?;
        let room_val = val.get("room").cloned().unwrap_or(val);
        serde_json::from_value(room_val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.create result: {err}")))
    }

    pub async fn groups_state(
        &self,
        room_id: &str,
        include_disbanded: bool,
        profile: Option<&str>,
    ) -> Result<GroupsStateResult> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert(
            "include_disbanded".to_string(),
            Value::Bool(include_disbanded),
        );
        let val = self
            .call_rpc("groups.state", Some(with_optional_profile(obj, profile)))
            .await?;
        serde_json::from_value(val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.state result: {err}")))
    }

    pub async fn groups_log(
        &self,
        room_id: &str,
        since_seq: i64,
        limit: Option<u32>,
        include_disbanded: bool,
        profile: Option<&str>,
    ) -> Result<GroupsLogResult> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert("since_seq".to_string(), Value::from(since_seq));
        if let Some(l) = limit {
            obj.insert("limit".to_string(), Value::from(l));
        }
        obj.insert(
            "include_disbanded".to_string(),
            Value::Bool(include_disbanded),
        );
        let val = self
            .call_rpc("groups.log", Some(with_optional_profile(obj, profile)))
            .await?;
        serde_json::from_value(val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.log result: {err}")))
    }

    pub async fn groups_send(
        &self,
        room_id: &str,
        event_id: Option<&str>,
        text: &str,
        thread_id: &str,
        profile: Option<&str>,
    ) -> Result<GroupsSendResult> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        if let Some(eid) = event_id {
            obj.insert("event_id".to_string(), Value::String(eid.to_string()));
        }
        obj.insert(
            "payload".to_string(),
            json!({
                "text": text,
                "thread_id": thread_id,
            }),
        );
        let val = self
            .call_rpc("groups.send", Some(with_optional_profile(obj, profile)))
            .await?;
        serde_json::from_value(val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.send result: {err}")))
    }

    pub async fn groups_rename(
        &self,
        room_id: &str,
        event_id: &str,
        name: &str,
        profile: Option<&str>,
    ) -> Result<Room> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert("event_id".to_string(), Value::String(event_id.to_string()));
        obj.insert("name".to_string(), Value::String(name.to_string()));
        let val = self
            .call_rpc("groups.rename", Some(with_optional_profile(obj, profile)))
            .await?;
        let room_val = val.get("room").cloned().unwrap_or(val);
        serde_json::from_value(room_val)
            .map_err(|err| HermesError::Protocol(format!("invalid groups.rename result: {err}")))
    }

    pub async fn groups_stop(
        &self,
        room_id: &str,
        cancel_id: Option<&str>,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        if let Some(cid) = cancel_id {
            obj.insert("cancel_id".to_string(), Value::String(cid.to_string()));
        }
        self.call_rpc("groups.stop", Some(with_optional_profile(obj, profile)))
            .await
    }

    pub async fn groups_disband(
        &self,
        room_id: &str,
        cancel_id: Option<&str>,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        if let Some(cid) = cancel_id {
            obj.insert("cancel_id".to_string(), Value::String(cid.to_string()));
        }
        self.call_rpc("groups.disband", Some(with_optional_profile(obj, profile)))
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn groups_approve(
        &self,
        room_id: &str,
        member_id: &str,
        task_id: &str,
        execution_generation: i64,
        choice: &str,
        request_id: &str,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert(
            "member_id".to_string(),
            Value::String(member_id.to_string()),
        );
        obj.insert("task_id".to_string(), Value::String(task_id.to_string()));
        obj.insert(
            "execution_generation".to_string(),
            Value::from(execution_generation),
        );
        obj.insert("choice".to_string(), Value::String(choice.to_string()));
        obj.insert(
            "request_id".to_string(),
            Value::String(request_id.to_string()),
        );
        self.call_rpc("groups.approve", Some(with_optional_profile(obj, profile)))
            .await
    }

    pub async fn groups_retry(
        &self,
        room_id: &str,
        member_id: &str,
        task_id: &str,
        execution_generation: i64,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert(
            "member_id".to_string(),
            Value::String(member_id.to_string()),
        );
        obj.insert("task_id".to_string(), Value::String(task_id.to_string()));
        obj.insert(
            "execution_generation".to_string(),
            Value::from(execution_generation),
        );
        self.call_rpc("groups.retry", Some(with_optional_profile(obj, profile)))
            .await
    }

    pub async fn groups_discard(
        &self,
        room_id: &str,
        member_id: &str,
        task_id: &str,
        execution_generation: i64,
        profile: Option<&str>,
    ) -> Result<Value> {
        let mut obj = Map::new();
        obj.insert("room_id".to_string(), Value::String(room_id.to_string()));
        obj.insert(
            "member_id".to_string(),
            Value::String(member_id.to_string()),
        );
        obj.insert("task_id".to_string(), Value::String(task_id.to_string()));
        obj.insert(
            "execution_generation".to_string(),
            Value::from(execution_generation),
        );
        self.call_rpc("groups.discard", Some(with_optional_profile(obj, profile)))
            .await
    }
}
