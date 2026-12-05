//! Asynchronous TDLib transport abstraction and deterministic in-memory mock transport.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{json, Value};
use tokio::sync::broadcast;

use crate::error::TdError;
use crate::types::TdUpdate;

/// Default broadcast channel capacity for incoming TDLib updates.
pub const DEFAULT_UPDATE_CHANNEL_CAPACITY: usize = 512;

/// Transport interface decoupling [`crate::TdClient`] from the live `tdjson` C ABI.
#[async_trait]
pub trait TdTransport: Send + Sync {
    /// Sends an asynchronous TDLib JSON request and awaits its correlated `@extra` response.
    async fn send_raw(&self, request: Value) -> Result<Value, TdError>;

    /// Subscribes to the broadcast stream of incoming asynchronous [`TdUpdate`] events.
    fn subscribe_updates(&self) -> broadcast::Receiver<TdUpdate>;

    /// Executes a synchronous TDLib JSON method via `td_execute`.
    fn execute_sync(&self, request: Value) -> Result<Value, TdError>;
}

/// Boxed responder callback invoked by [`MockTdTransport`] for a given `@type`.
pub type MockResponder = Box<dyn Fn(&Value) -> Result<Value, TdError> + Send + Sync>;

type QueuedResponseMap = HashMap<String, VecDeque<Result<Value, TdError>>>;

/// Deterministic in-memory [`TdTransport`] for offline unit and integration tests.
///
/// Records every sent request, supports per-`@type` responders and FIFO response queues,
/// and allows pushing arbitrary [`TdUpdate`] events into subscribers.
#[derive(Clone)]
pub struct MockTdTransport {
    recorded: Arc<Mutex<Vec<Value>>>,
    sync_recorded: Arc<Mutex<Vec<Value>>>,
    responders: Arc<Mutex<HashMap<String, MockResponder>>>,
    queued: Arc<Mutex<QueuedResponseMap>>,
    updates_tx: broadcast::Sender<TdUpdate>,
}

impl Default for MockTdTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl MockTdTransport {
    /// Creates a new [`MockTdTransport`] with default broadcast channel capacity.
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_UPDATE_CHANNEL_CAPACITY)
    }

    /// Creates a new [`MockTdTransport`] with an explicit update broadcast buffer size.
    pub fn with_capacity(capacity: usize) -> Self {
        let (updates_tx, _) = broadcast::channel(capacity.max(1));
        Self {
            recorded: Arc::new(Mutex::new(Vec::new())),
            sync_recorded: Arc::new(Mutex::new(Vec::new())),
            responders: Arc::new(Mutex::new(HashMap::new())),
            queued: Arc::new(Mutex::new(HashMap::new())),
            updates_tx,
        }
    }

    /// Registers a reusable responder callback for requests matching `request_type` (`@type`).
    pub fn register_responder<F>(&self, request_type: impl Into<String>, responder: F)
    where
        F: Fn(&Value) -> Result<Value, TdError> + Send + Sync + 'static,
    {
        if let Ok(mut map) = self.responders.lock() {
            map.insert(request_type.into(), Box::new(responder));
        }
    }

    /// Registers a static JSON response for requests matching `request_type` (`@type`).
    pub fn register_static_response(&self, request_type: impl Into<String>, response: Value) {
        self.register_responder(request_type, move |_| Ok(response.clone()));
    }

    /// Enqueues a one-shot response (FIFO) for requests matching `request_type` (`@type`).
    ///
    /// Queued responses take precedence over persistent responders registered with
    /// [`Self::register_responder`].
    pub fn enqueue_response(
        &self,
        request_type: impl Into<String>,
        response: Result<Value, TdError>,
    ) {
        if let Ok(mut map) = self.queued.lock() {
            map.entry(request_type.into())
                .or_default()
                .push_back(response);
        }
    }

    /// Pushes a typed [`TdUpdate`] into all active subscribers.
    pub fn push_update(&self, update: TdUpdate) {
        let _ = self.updates_tx.send(update);
    }

    /// Parses a raw TDLib JSON update frame and pushes it into all active subscribers.
    pub fn push_raw_update(&self, raw: Value) {
        self.push_update(TdUpdate::from_json(raw));
    }

    /// Returns a snapshot of all requests passed to [`TdTransport::send_raw`].
    pub fn recorded_requests(&self) -> Vec<Value> {
        self.recorded
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Returns a snapshot of all requests passed to [`TdTransport::execute_sync`].
    pub fn recorded_sync_requests(&self) -> Vec<Value> {
        self.sync_recorded
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Clears recorded async and sync request logs.
    pub fn clear_recorded(&self) {
        if let Ok(mut guard) = self.recorded.lock() {
            guard.clear();
        }
        if let Ok(mut guard) = self.sync_recorded.lock() {
            guard.clear();
        }
    }

    fn dispatch(&self, request: &Value) -> Result<Value, TdError> {
        let req_type = request
            .get("@type")
            .and_then(Value::as_str)
            .unwrap_or_default();

        if let Ok(mut queue_map) = self.queued.lock() {
            if let Some(queue) = queue_map.get_mut(req_type) {
                if let Some(next) = queue.pop_front() {
                    return next;
                }
            }
        }

        if let Ok(resp_map) = self.responders.lock() {
            if let Some(handler) = resp_map.get(req_type) {
                return handler(request);
            }
        }

        Ok(json!({ "@type": "ok" }))
    }
}

#[async_trait]
impl TdTransport for MockTdTransport {
    async fn send_raw(&self, request: Value) -> Result<Value, TdError> {
        if let Ok(mut guard) = self.recorded.lock() {
            guard.push(request.clone());
        }
        self.dispatch(&request)
    }

    fn subscribe_updates(&self) -> broadcast::Receiver<TdUpdate> {
        self.updates_tx.subscribe()
    }

    fn execute_sync(&self, request: Value) -> Result<Value, TdError> {
        if let Ok(mut guard) = self.sync_recorded.lock() {
            guard.push(request.clone());
        }
        self.dispatch(&request)
    }
}
