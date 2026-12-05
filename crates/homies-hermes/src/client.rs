//! Async WebSocket JSON-RPC 2.0 client for Hermes Agent `hermes-gateway-v1`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Map, Value};
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};
use tokio::time::timeout;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::error::{HermesError, Result};
use crate::io_loop::{
    run_io_loop, wait_for_gateway_ready, IoLoopContext, OutboundCommand, PendingMap,
};
use crate::protocol::{
    ClientCapabilities, GatewayEvent, GatewayReadyPayload, ProfileInfo, RpcId, RpcNotification,
    RpcRequest, ServerPromptResponse, SubagentInfo, TranscriptPage, GATEWAY_SUBPROTOCOL,
    GATEWAY_TICKET_SUBPROTOCOL_PREFIX, MAX_TRANSCRIPT_PAGE_BYTES,
};
use crate::registry::AgentEndpoint;
use crate::ticket::{build_http_client, ensure_rustls_provider, mint_gateway_ticket};

const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_HEARTBEAT_INTERVAL: Duration = Duration::from_secs(25);
const DEFAULT_EVENT_CHANNEL_CAPACITY: usize = 256;
const OUTBOUND_QUEUE_CAPACITY: usize = 128;
const SEC_WEBSOCKET_PROTOCOL_HEADER: &str = "Sec-WebSocket-Protocol";

/// Tunable timeouts and channel sizes for `GatewayClient`.
#[derive(Debug, Clone)]
pub struct GatewayConfig {
    pub handshake_timeout: Duration,
    pub request_timeout: Duration,
    pub heartbeat_interval: Duration,
    pub event_channel_capacity: usize,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self {
            handshake_timeout: DEFAULT_HANDSHAKE_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            heartbeat_interval: DEFAULT_HEARTBEAT_INTERVAL,
            event_channel_capacity: DEFAULT_EVENT_CHANNEL_CAPACITY,
        }
    }
}

/// Reusable factory that mints tickets and establishes `hermes-gateway-v1` connections.
#[derive(Debug, Clone)]
pub struct GatewayClient {
    http: reqwest::Client,
    config: GatewayConfig,
}

impl GatewayClient {
    /// Construct a `GatewayClient` with default timeouts and hardened HTTP transport.
    pub fn new() -> Result<Self> {
        Self::with_config(GatewayConfig::default())
    }

    /// Construct a `GatewayClient` with custom timing and buffer configuration.
    pub fn with_config(config: GatewayConfig) -> Result<Self> {
        let http = build_http_client()?;
        Ok(Self { http, config })
    }

    /// Construct a `GatewayClient` using a caller-supplied `reqwest::Client`.
    pub fn with_http_client(http: reqwest::Client, config: GatewayConfig) -> Self {
        ensure_rustls_provider();
        Self { http, config }
    }

    /// Return the active client configuration.
    pub fn config(&self) -> &GatewayConfig {
        &self.config
    }

    /// Mint a single-use socket ticket over HTTP, then connect and complete the handshake.
    pub async fn connect(
        &self,
        endpoint: &AgentEndpoint,
        session_token: &str,
    ) -> Result<GatewayConnection> {
        let minted = mint_gateway_ticket(&self.http, endpoint, session_token).await?;
        self.connect_with_ticket(endpoint, &minted.ticket).await
    }

    /// Connect to an endpoint using an already-minted single-use gateway ticket.
    pub async fn connect_with_ticket(
        &self,
        endpoint: &AgentEndpoint,
        ticket: &str,
    ) -> Result<GatewayConnection> {
        ensure_rustls_provider();
        endpoint.validate()?;

        let clean_ticket = ticket.trim();
        if clean_ticket.is_empty() {
            return Err(HermesError::Protocol(
                "gateway ticket must not be empty".to_string(),
            ));
        }

        let ws_url = endpoint.ws_url()?;
        let mut request = ws_url
            .as_str()
            .into_client_request()
            .map_err(|err| HermesError::InvalidEndpoint(err.to_string()))?;

        let subprotocols = format!(
            "{GATEWAY_SUBPROTOCOL}, {GATEWAY_TICKET_SUBPROTOCOL_PREFIX}{clean_ticket}"
        );
        let header_value = HeaderValue::from_str(&subprotocols).map_err(|err| {
            HermesError::Protocol(format!("invalid Sec-WebSocket-Protocol header: {err}"))
        })?;
        request
            .headers_mut()
            .insert(SEC_WEBSOCKET_PROTOCOL_HEADER, header_value);

        let (ws_stream, http_response) = timeout(self.config.handshake_timeout, connect_async(request))
            .await
            .map_err(|_| HermesError::Timeout)?
            .map_err(|err| HermesError::WebSocket(err.to_string()))?;

        let selected = http_response
            .headers()
            .get(SEC_WEBSOCKET_PROTOCOL_HEADER)
            .ok_or_else(|| {
                HermesError::Protocol(format!(
                    "missing negotiated '{SEC_WEBSOCKET_PROTOCOL_HEADER}' header; expected '{GATEWAY_SUBPROTOCOL}'"
                ))
            })?;
        let negotiated = selected.to_str().map_err(|err| {
            HermesError::Protocol(format!("invalid negotiated subprotocol header: {err}"))
        })?;
        if negotiated != GATEWAY_SUBPROTOCOL {
            return Err(HermesError::Protocol(format!(
                "unexpected negotiated subprotocol '{negotiated}'; expected '{GATEWAY_SUBPROTOCOL}'"
            )));
        }

        let (mut ws_sink, mut ws_reader) = ws_stream.split();
        let (ready_payload, trailing_frames) = timeout(
            self.config.handshake_timeout,
            wait_for_gateway_ready(&mut ws_sink, &mut ws_reader),
        )
        .await
        .map_err(|_| HermesError::Timeout)??;

        let caps = ClientCapabilities {
            server_requests: true,
        };
        let caps_params = serde_json::to_value(caps).map_err(|err| {
            HermesError::Protocol(format!("failed to encode client.capabilities: {err}"))
        })?;
        let caps_line = RpcNotification::new("client.capabilities", Some(caps_params))
            .to_ndjson_line()?;
        timeout(
            self.config.request_timeout,
            ws_sink.send(Message::Text(caps_line.into())),
        )
        .await
        .map_err(|_| HermesError::Timeout)?
        .map_err(|err| HermesError::WebSocket(format!("failed sending capabilities: {err}")))?;

        let (events_tx, _) = broadcast::channel(self.config.event_channel_capacity.max(16));
        let (outbound_tx, outbound_rx) = mpsc::channel(OUTBOUND_QUEUE_CAPACITY);
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let connected = Arc::new(AtomicBool::new(true));

        let io_ctx = IoLoopContext {
            pending: Arc::clone(&pending),
            events_tx: events_tx.clone(),
            connected: Arc::clone(&connected),
            send_timeout: self.config.request_timeout,
            heartbeat_interval: self.config.heartbeat_interval,
        };
        tokio::spawn(run_io_loop(
            ws_sink,
            ws_reader,
            outbound_rx,
            trailing_frames,
            io_ctx,
        ));

        Ok(GatewayConnection {
            inner: Arc::new(ConnectionInner {
                endpoint_id: endpoint.id.clone(),
                ready: ready_payload,
                outbound_tx,
                pending,
                events_tx,
                next_req_id: AtomicU64::new(1),
                request_timeout: self.config.request_timeout,
                connected,
            }),
        })
    }
}

/// Active `hermes-gateway-v1` WebSocket JSON-RPC connection.
#[derive(Debug, Clone)]
pub struct GatewayConnection {
    inner: Arc<ConnectionInner>,
}

#[derive(Debug)]
struct ConnectionInner {
    endpoint_id: String,
    ready: GatewayReadyPayload,
    outbound_tx: mpsc::Sender<OutboundCommand>,
    pending: PendingMap,
    events_tx: broadcast::Sender<GatewayEvent>,
    next_req_id: AtomicU64,
    request_timeout: Duration,
    connected: Arc<AtomicBool>,
}

impl GatewayConnection {
    /// Endpoint ID associated with this connection.
    pub fn endpoint_id(&self) -> &str {
        &self.inner.endpoint_id
    }

    /// Initial `gateway.ready` metadata received during the handshake.
    pub fn ready_payload(&self) -> &GatewayReadyPayload {
        &self.inner.ready
    }

    /// Subscribe to streaming deltas, tool events, and interactive server requests.
    pub fn subscribe(&self) -> broadcast::Receiver<GatewayEvent> {
        self.inner.events_tx.subscribe()
    }

    /// Return true while the background WebSocket I/O task is alive.
    pub fn is_connected(&self) -> bool {
        self.inner.connected.load(Ordering::SeqCst)
    }

    /// Invoke an arbitrary JSON-RPC 2.0 method and await its correlated response.
    pub async fn call_rpc(&self, method: &str, params: Option<Value>) -> Result<Value> {
        if !self.is_connected() {
            return Err(HermesError::Disconnected);
        }
        let id = RpcId::from(self.inner.next_req_id.fetch_add(1, Ordering::Relaxed));
        let key = id.to_key();
        let line = RpcRequest::new(id, method, params).to_ndjson_line()?;

        let (resp_tx, resp_rx) = oneshot::channel();
        {
            let mut guard = self.inner.pending.lock().await;
            guard.insert(key.clone(), resp_tx);
        }

        if let Err(err) = self.send_raw_text(line).await {
            self.inner.pending.lock().await.remove(&key);
            return Err(err);
        }

        match timeout(self.inner.request_timeout, resp_rx).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(HermesError::Closed),
            Err(_) => {
                self.inner.pending.lock().await.remove(&key);
                Err(HermesError::Timeout)
            }
        }
    }

    /// Send a user prompt message to the Hermes gateway.
    pub async fn send_message(&self, session_id: Option<&str>, text: &str) -> Result<Value> {
        let mut params = Map::new();
        params.insert("text".to_string(), Value::String(text.to_string()));
        if let Some(sid) = session_id {
            params.insert("session_id".to_string(), Value::String(sid.to_string()));
        }
        self.call_rpc("message.send", Some(Value::Object(params))).await
    }

    /// Send a JSON-RPC 2.0 response to an interactive `srq-<n>` server request.
    pub async fn respond_server_request(&self, request_id: &str, result: Value) -> Result<()> {
        if !self.is_connected() {
            return Err(HermesError::Disconnected);
        }
        let line = ServerPromptResponse::new(request_id, result).to_ndjson_line()?;
        self.send_raw_text(line).await
    }

    /// List configured Hermes profiles via `profiles.list`.
    pub async fn profiles_list(&self) -> Result<Vec<ProfileInfo>> {
        let value = self.call_rpc("profiles.list", None).await?;
        let list_val = value.get("profiles").cloned().unwrap_or(value);
        serde_json::from_value(list_val)
            .map_err(|err| HermesError::Protocol(format!("invalid profiles.list result: {err}")))
    }

    /// Fetch a cursor-paginated session transcript via `session.transcript`.
    pub async fn session_transcript(
        &self,
        session_id: &str,
        cursor: Option<&str>,
        limit: Option<u32>,
    ) -> Result<TranscriptPage> {
        let mut params = Map::new();
        params.insert(
            "session_id".to_string(),
            Value::String(session_id.to_string()),
        );
        if let Some(cur) = cursor {
            params.insert("cursor".to_string(), Value::String(cur.to_string()));
        }
        if let Some(lim) = limit {
            params.insert("limit".to_string(), Value::from(lim));
        }
        let value = self
            .call_rpc("session.transcript", Some(Value::Object(params)))
            .await?;
        let encoded_len = serde_json::to_vec(&value).map(|b| b.len()).unwrap_or(0);
        if encoded_len > MAX_TRANSCRIPT_PAGE_BYTES {
            return Err(HermesError::Protocol(format!(
                "transcript page exceeded {} bytes limit",
                MAX_TRANSCRIPT_PAGE_BYTES
            )));
        }
        serde_json::from_value(value).map_err(|err| {
            HermesError::Protocol(format!("invalid session.transcript result: {err}"))
        })
    }

    /// List active and recent subagents via `subagent.list`.
    pub async fn subagent_list(&self) -> Result<Vec<SubagentInfo>> {
        let value = self.call_rpc("subagent.list", None).await?;
        let list_val = value.get("subagents").cloned().unwrap_or(value);
        serde_json::from_value(list_val)
            .map_err(|err| HermesError::Protocol(format!("invalid subagent.list result: {err}")))
    }

    /// Tail live output for a subagent via `subagent.tail`.
    pub async fn subagent_tail(&self, subagent_id: &str) -> Result<Value> {
        self.call_rpc("subagent.tail", Some(json!({ "subagent_id": subagent_id })))
            .await
    }

    /// Send mid-run steering guidance to a subagent via `subagent.steer`.
    pub async fn subagent_steer(&self, subagent_id: &str, message: &str) -> Result<Value> {
        self.call_rpc(
            "subagent.steer",
            Some(json!({ "subagent_id": subagent_id, "message": message })),
        )
        .await
    }

    /// Interrupt a running subagent via `subagent.interrupt`.
    pub async fn subagent_interrupt(&self, subagent_id: &str) -> Result<Value> {
        self.call_rpc(
            "subagent.interrupt",
            Some(json!({ "subagent_id": subagent_id })),
        )
        .await
    }

    /// Gracefully close the gateway WebSocket connection.
    pub async fn close(&self) -> Result<()> {
        if !self.is_connected() {
            return Ok(());
        }
        let (ack_tx, ack_rx) = oneshot::channel();
        if self
            .inner
            .outbound_tx
            .send(OutboundCommand::Close { ack: ack_tx })
            .await
            .is_err()
        {
            self.inner.connected.store(false, Ordering::SeqCst);
            return Ok(());
        }
        let _ = timeout(Duration::from_secs(5), ack_rx).await;
        self.inner.connected.store(false, Ordering::SeqCst);
        Ok(())
    }

    async fn send_raw_text(&self, payload: String) -> Result<()> {
        let (ack_tx, ack_rx) = oneshot::channel();
        timeout(
            self.inner.request_timeout,
            self.inner
                .outbound_tx
                .send(OutboundCommand::SendText { payload, ack: ack_tx }),
        )
        .await
        .map_err(|_| HermesError::Timeout)?
        .map_err(|_| HermesError::Disconnected)?;

        match timeout(self.inner.request_timeout, ack_rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(HermesError::Closed),
            Err(_) => Err(HermesError::Timeout),
        }
    }
}
