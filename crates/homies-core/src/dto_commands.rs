//! Typed UI commands (`CoreCommand`) and engine broadcast events (`CoreEvent`).

use std::fmt;

use homies_hermes::AgentEndpoint;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dto_views::{AppStateSnapshot, GroupCreationProgress};

/// Specification for one bot member when creating a Multiplayer group chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMemberSpec {
    pub gateway_id: String,
    pub profile: String,
    pub handle: String,
    pub display_name: String,
}

/// Commands dispatched by the UI/shell into `HomiesEngine::dispatch`.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum CoreCommand {
    SetPasscode {
        passcode: String,
    },
    LockApp,
    UnlockWithPasscode {
        passcode: String,
    },
    RegisterGateway {
        endpoint: AgentEndpoint,
        #[serde(default)]
        secret: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cf_access_client_secret: Option<String>,
    },
    ImportConduitUri {
        uri: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gateway_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display_name: Option<String>,
    },
    AutoImportLocal,
    UpdateGatewaySecret {
        gateway_id: String,
        secret: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cf_access_client_secret: Option<String>,
    },
    RemoveGateway {
        gateway_id: String,
    },
    ConnectGateway {
        gateway_id: String,
    },
    DisconnectGateway {
        gateway_id: String,
    },
    RefreshAll,
    SetupGatewayMultiplayer {
        gateway_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        #[serde(default)]
        interrupt: bool,
    },
    LinkGateways {
        host_gateway_id: String,
        target_gateway_id: String,
        #[serde(default)]
        mark_own: bool,
    },
    SetGatewayLinkOwn {
        gateway_id: String,
        link_id: String,
        own: bool,
    },
    UnlinkGateway {
        gateway_id: String,
        link_id: String,
    },
    OpenConversation {
        conversation_id: String,
    },
    LoadMoreMessages {
        conversation_id: String,
    },
    CreateDirectChat {
        gateway_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reasoning_effort: Option<String>,
    },
    SendMessage {
        conversation_id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reasoning_effort: Option<String>,
    },
    StopConversation {
        conversation_id: String,
    },
    TogglePinConversation {
        conversation_id: String,
        is_pinned: bool,
    },
    ToggleArchiveConversation {
        conversation_id: String,
        is_archived: bool,
    },
    SetConversationDraft {
        conversation_id: String,
        text: String,
    },
    CreateGroup {
        name: String,
        host_gateway_id: String,
        members: Vec<GroupMemberSpec>,
        #[serde(default)]
        mark_own_fleet: bool,
    },
    RenameGroup {
        room_id: String,
        name: String,
    },
    DisbandGroup {
        room_id: String,
    },
    LeaveGroup {
        gateway_id: String,
        link_id: String,
        room_id: String,
    },
    AcceptGroupInvite {
        gateway_id: String,
        link_id: String,
        room_id: String,
        #[serde(default)]
        profiles: Vec<GroupMemberSpec>,
    },
    DeclineGroupInvite {
        gateway_id: String,
        link_id: String,
        room_id: String,
    },
    UpdateRoomMemberChoices {
        gateway_id: String,
        room_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<String>,
        choices: Value,
    },
    RemoveGroupMember {
        room_id: String,
        member: String,
    },
    RespondWaiting {
        item_id: String,
        choice: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer_text: Option<String>,
    },
    ListSubagents {
        gateway_id: String,
    },
    TailSubagent {
        gateway_id: String,
        subagent_id: String,
    },
}

impl fmt::Debug for CoreCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SetPasscode { .. } => f.write_str("SetPasscode { passcode: [REDACTED] }"),
            Self::UnlockWithPasscode { .. } => {
                f.write_str("UnlockWithPasscode { passcode: [REDACTED] }")
            }
            Self::RegisterGateway { endpoint, .. } => f
                .debug_struct("RegisterGateway")
                .field("endpoint_id", &endpoint.id)
                .field("secret", &"[REDACTED]")
                .finish(),
            Self::ImportConduitUri {
                gateway_id,
                display_name,
                ..
            } => f
                .debug_struct("ImportConduitUri")
                .field("uri", &"[REDACTED]")
                .field("gateway_id", gateway_id)
                .field("display_name", display_name)
                .finish(),
            Self::AutoImportLocal => f.write_str("AutoImportLocal"),
            Self::UpdateGatewaySecret { gateway_id, .. } => f
                .debug_struct("UpdateGatewaySecret")
                .field("gateway_id", gateway_id)
                .field("secret", &"[REDACTED]")
                .field("cf_access_client_secret", &"[REDACTED]")
                .finish(),
            Self::RespondWaiting {
                item_id, choice, ..
            } => f
                .debug_struct("RespondWaiting")
                .field("item_id", item_id)
                .field("choice", choice)
                .field("answer_text", &"[REDACTED]")
                .finish(),
            Self::LockApp => f.write_str("LockApp"),
            Self::RemoveGateway { gateway_id } => f
                .debug_struct("RemoveGateway")
                .field("gateway_id", gateway_id)
                .finish(),
            Self::ConnectGateway { gateway_id } => f
                .debug_struct("ConnectGateway")
                .field("gateway_id", gateway_id)
                .finish(),
            Self::DisconnectGateway { gateway_id } => f
                .debug_struct("DisconnectGateway")
                .field("gateway_id", gateway_id)
                .finish(),
            Self::RefreshAll => f.write_str("RefreshAll"),
            Self::SetupGatewayMultiplayer {
                gateway_id,
                profile,
                interrupt,
            } => f
                .debug_struct("SetupGatewayMultiplayer")
                .field("gateway_id", gateway_id)
                .field("profile", profile)
                .field("interrupt", interrupt)
                .finish(),
            Self::LinkGateways {
                host_gateway_id,
                target_gateway_id,
                mark_own,
            } => f
                .debug_struct("LinkGateways")
                .field("host_gateway_id", host_gateway_id)
                .field("target_gateway_id", target_gateway_id)
                .field("mark_own", mark_own)
                .finish(),
            Self::SetGatewayLinkOwn {
                gateway_id,
                link_id,
                own,
            } => f
                .debug_struct("SetGatewayLinkOwn")
                .field("gateway_id", gateway_id)
                .field("link_id", link_id)
                .field("own", own)
                .finish(),
            Self::UnlinkGateway {
                gateway_id,
                link_id,
            } => f
                .debug_struct("UnlinkGateway")
                .field("gateway_id", gateway_id)
                .field("link_id", link_id)
                .finish(),
            Self::OpenConversation { conversation_id } => f
                .debug_struct("OpenConversation")
                .field("conversation_id", conversation_id)
                .finish(),
            Self::LoadMoreMessages { conversation_id } => f
                .debug_struct("LoadMoreMessages")
                .field("conversation_id", conversation_id)
                .finish(),
            Self::CreateDirectChat {
                gateway_id,
                profile,
                title,
                model,
                reasoning_effort,
            } => f
                .debug_struct("CreateDirectChat")
                .field("gateway_id", gateway_id)
                .field("profile", profile)
                .field("title", title)
                .field("model", model)
                .field("reasoning_effort", reasoning_effort)
                .finish(),
            Self::SendMessage {
                conversation_id,
                text,
                thread_id,
                model,
                reasoning_effort,
            } => f
                .debug_struct("SendMessage")
                .field("conversation_id", conversation_id)
                .field("text_len", &text.len())
                .field("thread_id", thread_id)
                .field("model", model)
                .field("reasoning_effort", reasoning_effort)
                .finish(),
            Self::StopConversation { conversation_id } => f
                .debug_struct("StopConversation")
                .field("conversation_id", conversation_id)
                .finish(),
            Self::TogglePinConversation {
                conversation_id,
                is_pinned,
            } => f
                .debug_struct("TogglePinConversation")
                .field("conversation_id", conversation_id)
                .field("is_pinned", is_pinned)
                .finish(),
            Self::ToggleArchiveConversation {
                conversation_id,
                is_archived,
            } => f
                .debug_struct("ToggleArchiveConversation")
                .field("conversation_id", conversation_id)
                .field("is_archived", is_archived)
                .finish(),
            Self::SetConversationDraft {
                conversation_id,
                text,
            } => f
                .debug_struct("SetConversationDraft")
                .field("conversation_id", conversation_id)
                .field("text_len", &text.len())
                .finish(),
            Self::CreateGroup {
                name,
                host_gateway_id,
                members,
                mark_own_fleet,
            } => f
                .debug_struct("CreateGroup")
                .field("name", name)
                .field("host_gateway_id", host_gateway_id)
                .field("member_count", &members.len())
                .field("mark_own_fleet", mark_own_fleet)
                .finish(),
            Self::RenameGroup { room_id, name } => f
                .debug_struct("RenameGroup")
                .field("room_id", room_id)
                .field("name", name)
                .finish(),
            Self::DisbandGroup { room_id } => f
                .debug_struct("DisbandGroup")
                .field("room_id", room_id)
                .finish(),
            Self::LeaveGroup {
                gateway_id,
                link_id,
                room_id,
            } => f
                .debug_struct("LeaveGroup")
                .field("gateway_id", gateway_id)
                .field("link_id", link_id)
                .field("room_id", room_id)
                .finish(),
            Self::AcceptGroupInvite {
                gateway_id,
                link_id,
                room_id,
                profiles,
            } => f
                .debug_struct("AcceptGroupInvite")
                .field("gateway_id", gateway_id)
                .field("link_id", link_id)
                .field("room_id", room_id)
                .field("profiles", &profiles.len())
                .finish(),
            Self::DeclineGroupInvite {
                gateway_id,
                link_id,
                room_id,
            } => f
                .debug_struct("DeclineGroupInvite")
                .field("gateway_id", gateway_id)
                .field("link_id", link_id)
                .field("room_id", room_id)
                .finish(),
            Self::UpdateRoomMemberChoices {
                gateway_id,
                room_id,
                profile,
                ..
            } => f
                .debug_struct("UpdateRoomMemberChoices")
                .field("gateway_id", gateway_id)
                .field("room_id", room_id)
                .field("profile", profile)
                .finish(),
            Self::RemoveGroupMember { room_id, member } => f
                .debug_struct("RemoveGroupMember")
                .field("room_id", room_id)
                .field("member", member)
                .finish(),
            Self::ListSubagents { gateway_id } => f
                .debug_struct("ListSubagents")
                .field("gateway_id", gateway_id)
                .finish(),
            Self::TailSubagent {
                gateway_id,
                subagent_id,
            } => f
                .debug_struct("TailSubagent")
                .field("gateway_id", gateway_id)
                .field("subagent_id", subagent_id)
                .finish(),
        }
    }
}

/// Typed events emitted by `HomiesEngine` to Tauri IPC / frontend listeners.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CoreEvent {
    StateUpdated {
        snapshot: Box<AppStateSnapshot>,
    },
    GroupCreationUpdated {
        progress: GroupCreationProgress,
    },
    SubagentTailReceived {
        gateway_id: String,
        subagent_id: String,
        tail: Value,
    },
    ToastNotice {
        level: String,
        message: String,
    },
    IndexSalvaged {
        path: String,
        reason: String,
    },
}
