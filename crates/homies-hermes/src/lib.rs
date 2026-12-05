//! Direct Hermes Agent `hermes-gateway-v1` WebSocket JSON-RPC 2.0 client.

pub mod client;
pub mod error;
pub mod events;
mod io_loop;
pub mod protocol;
pub mod registry;
pub mod ticket;

pub use client::{GatewayClient, GatewayConfig, GatewayConnection};
pub use error::{HermesError, Result};
pub use events::{
    notification_to_event, server_request_to_event, ClientCapabilities, GatewayEvent,
    GatewayReadyPayload, ProfileInfo, ServerPromptKind, ServerPromptRequest, ServerPromptResponse,
    SubagentInfo, TranscriptPage,
};
pub use protocol::{
    parse_ndjson_frames, parse_ndjson_line, IncomingFrame, RpcErrorObject, RpcId, RpcNotification,
    RpcRequest, RpcResponse, GATEWAY_SUBPROTOCOL, GATEWAY_TICKET_SUBPROTOCOL_PREFIX,
    JSONRPC_VERSION, MAX_TRANSCRIPT_PAGE_BYTES,
};
pub use registry::{AgentEndpoint, FleetRegistry};
pub use ticket::{
    build_http_client, ensure_rustls_provider, mint_gateway_ticket, TicketResponse,
    SESSION_TOKEN_HEADER,
};
