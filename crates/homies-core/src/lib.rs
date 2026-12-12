//! UI-agnostic multi-gateway Hermes Conduit domain engine and encrypted store.

mod attachments;
pub mod auto_import;
mod auto_import_parsers;
mod direct_waiting;
pub mod dto;
mod dto_commands;
mod dto_commands_debug;
mod dto_views;
pub mod engine;
mod engine_config;
mod engine_gateways;
mod engine_groups;
mod engine_history;
pub mod engine_identity;
mod engine_messaging;
mod engine_messaging_intents;
mod engine_messaging_reconcile;
mod engine_sync;
mod engine_ws_events;
pub mod error;
pub mod group_orchestrator;
mod history_parse;
mod instance_identity;
mod message_merge;
pub mod room_aggregator;
mod room_waiting;
pub mod state;
mod state_views;
pub mod store;
pub mod store_intents;
mod turn_complete;
mod waiting_answers;

pub use homies_hermes;
pub use homies_security;

pub use dto::{
    AppStateSnapshot, AttachmentInput, AttachmentView, ConversationKind, CoreCommand, CoreEvent,
    FleetHealth, GatewayView, GroupCreationProgress, GroupMemberSpec, RoomTransportKind,
    ToolEventView, UnifiedConversationSummary, UnifiedMessage, UnifiedRoomMember, WaitingItemKind,
    WaitingItemView,
};
pub use engine::HomiesEngine;
pub use engine_identity::{IdentityFileKind, IdentityFileReadResult, IdentityFileWriteResult};
pub use error::{CoreError, CoreResult};
pub use room_aggregator::{aggregate_rooms, GatewayRawSnapshot, UnifiedRoomState};
pub use state::{AppState, DirectChatRecord, GatewayRuntimeState};
pub use store::{ConversationPref, LocalIndexStore};
pub use store_intents::{
    OutboundIntent, OutboundIntentKind, OutboundIntentPayload, OutboundIntentStatus,
};
