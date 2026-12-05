//! Error types for the direct Hermes Agent gateway client.

use thiserror::Error;

/// Result alias for Hermes gateway operations.
pub type Result<T> = std::result::Result<T, HermesError>;

/// Errors returned by fleet registry, ticket minting, and gateway RPC operations.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HermesError {
    /// Endpoint configuration or URL failed validation.
    #[error("invalid Hermes endpoint: {0}")]
    InvalidEndpoint(String),

    /// HTTP socket-ticket minting returned a non-success status code.
    #[error("socket ticket mint failed with HTTP {status}: {body}")]
    TicketMintFailed { status: u16, body: String },

    /// Underlying WebSocket transport or handshake failure.
    #[error("websocket error: {0}")]
    WebSocket(String),

    /// Malformed NDJSON frame, invalid JSON-RPC payload, or subprotocol mismatch.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// Remote Hermes gateway returned a JSON-RPC 2.0 error object.
    #[error("JSON-RPC error {code}: {message}")]
    RpcError { code: i64, message: String },

    /// Handshake, write, or RPC response exceeded its configured deadline.
    #[error("operation timed out")]
    Timeout,

    /// Active WebSocket connection closed before completion.
    #[error("gateway connection closed")]
    Closed,

    /// Caller invoked an RPC on a disconnected gateway client.
    #[error("gateway client is disconnected")]
    Disconnected,
}
