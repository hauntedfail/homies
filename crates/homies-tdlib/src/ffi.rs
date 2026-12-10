//! Direct TDLib 1.8.71 (`tdjson`) dynamic FFI loader, single receive thread,
//! and monotonic `@extra` request/response correlation.

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_double, c_int};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use async_trait::async_trait;
use libloading::Library;
use serde_json::{json, Value};
use tokio::sync::{broadcast, oneshot};
use tracing::{debug, trace, warn};

use crate::error::TdError;
use crate::transport::{TdTransport, DEFAULT_UPDATE_CHANNEL_CAPACITY};
use crate::types::TdUpdate;

/// Default timeout when awaiting a correlated `@extra` response from TDLib.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Default polling interval passed to `td_receive` on the dedicated receive thread.
const RECEIVE_POLL_TIMEOUT_SECS: f64 = 0.5;

type TdCreateClientIdFn = unsafe extern "C" fn() -> c_int;
type TdSendFn = unsafe extern "C" fn(client_id: c_int, request: *const c_char);
type TdReceiveFn = unsafe extern "C" fn(timeout: c_double) -> *const c_char;
type TdExecuteFn = unsafe extern "C" fn(request: *const c_char) -> *const c_char;

/// Dynamically loaded handle to the TDLib `tdjson` C ABI shared library.
pub struct TdJsonLibrary {
    // Keep the loaded OS library alive for as long as the resolved function pointers exist.
    _library: Arc<Library>,
    create_client_id: TdCreateClientIdFn,
    send: TdSendFn,
    receive: TdReceiveFn,
    execute: TdExecuteFn,
}

// SAFETY: TDLib's `tdjson` C API (`td_create_client_id`, `td_send`, `td_receive`, `td_execute`)
// is explicitly documented as thread-safe across concurrent threads, and `_library` keeps
// the mapped shared object resident for the lifetime of `TdJsonLibrary`.
unsafe impl Send for TdJsonLibrary {}
unsafe impl Sync for TdJsonLibrary {}

impl TdJsonLibrary {
    /// Dynamically loads `tdjson` from `path` and resolves all four core C ABI symbols.
    ///
    /// Returns [`TdError::LibraryLoad`] if the shared library cannot be found or opened,
    /// and [`TdError::SymbolMissing`] if any required C symbol is absent.
    pub fn load(path: &Path) -> Result<Self, TdError> {
        // SAFETY: Loading a dynamic library by path is inherently unsafe in Rust because
        // library constructors execute OS code; callers supply the trusted bundled tdjson path.
        let library = unsafe { Library::new(path) }
            .map_err(|err| TdError::LibraryLoad(format!("{}: {err}", path.display())))?;

        // SAFETY: Symbol signatures match TDLib 1.8.71 `td/telegram/td_json_client.h`.
        let create_client_id: TdCreateClientIdFn = unsafe {
            *library
                .get::<TdCreateClientIdFn>(b"td_create_client_id\0")
                .map_err(|err| TdError::SymbolMissing {
                    symbol: "td_create_client_id",
                    detail: err.to_string(),
                })?
        };
        let send: TdSendFn = unsafe {
            *library
                .get::<TdSendFn>(b"td_send\0")
                .map_err(|err| TdError::SymbolMissing {
                    symbol: "td_send",
                    detail: err.to_string(),
                })?
        };
        let receive: TdReceiveFn = unsafe {
            *library
                .get::<TdReceiveFn>(b"td_receive\0")
                .map_err(|err| TdError::SymbolMissing {
                    symbol: "td_receive",
                    detail: err.to_string(),
                })?
        };
        let execute: TdExecuteFn = unsafe {
            *library
                .get::<TdExecuteFn>(b"td_execute\0")
                .map_err(|err| TdError::SymbolMissing {
                    symbol: "td_execute",
                    detail: err.to_string(),
                })?
        };

        Ok(Self {
            _library: Arc::new(library),
            create_client_id,
            send,
            receive,
            execute,
        })
    }

    /// Allocates a new TDLib client identifier via `td_create_client_id`.
    pub fn create_client_id(&self) -> i32 {
        // SAFETY: `td_create_client_id` takes no arguments and returns a new client id.
        unsafe { (self.create_client_id)() }
    }

    /// Sends a JSON request string to `client_id` via `td_send`.
    pub fn send(&self, client_id: i32, request_json: &str) -> Result<(), TdError> {
        let c_req = CString::new(request_json).map_err(|_| TdError::NullByte)?;
        // SAFETY: `c_req` is a valid NUL-terminated UTF-8 string for the duration of `td_send`.
        unsafe { (self.send)(client_id as c_int, c_req.as_ptr()) };
        Ok(())
    }

    /// Waits up to `timeout_secs` for the next incoming JSON frame via `td_receive`.
    pub fn receive(&self, timeout_secs: f64) -> Option<String> {
        // SAFETY: `td_receive` returns either NULL or a NUL-terminated UTF-8 string valid until
        // the next `td_receive` call on the same thread. We copy it immediately into a `String`.
        let ptr = unsafe { (self.receive)(timeout_secs as c_double) };
        if ptr.is_null() {
            return None;
        }
        let text = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        Some(text)
    }

    /// Executes a synchronous TDLib JSON request via `td_execute`.
    pub fn execute(&self, request_json: &str) -> Result<Option<String>, TdError> {
        let c_req = CString::new(request_json).map_err(|_| TdError::NullByte)?;
        // SAFETY: `td_execute` returns either NULL or a thread-local NUL-terminated string.
        let ptr = unsafe { (self.execute)(c_req.as_ptr()) };
        if ptr.is_null() {
            return Ok(None);
        }
        let text = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        Ok(Some(text))
    }
}

/// Concurrent `@extra` response correlator and update broadcast dispatcher.
///
/// Factored out from [`TdJsonTransport`] so deterministic tests can verify concurrent
/// correlation and update routing without a live `tdjson` binary.
pub struct ResponseCorrelator {
    next_extra: AtomicU64,
    pending: Mutex<HashMap<String, oneshot::Sender<Value>>>,
    updates_tx: broadcast::Sender<TdUpdate>,
}

impl ResponseCorrelator {
    /// Creates a new correlator with the specified update broadcast buffer capacity.
    pub fn new(update_capacity: usize) -> Self {
        let (updates_tx, _) = broadcast::channel(update_capacity.max(1));
        Self {
            next_extra: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            updates_tx,
        }
    }

    /// Allocates a unique monotonic `@extra` token and registers a oneshot waiter.
    pub fn register(&self) -> Result<(String, oneshot::Receiver<Value>), TdError> {
        let seq = self.next_extra.fetch_add(1, Ordering::Relaxed);
        let extra = format!("homies-{seq}");
        let (tx, rx) = oneshot::channel();
        let mut pending = self.pending.lock().map_err(|_| TdError::TransportClosed)?;
        pending.insert(extra.clone(), tx);
        Ok((extra, rx))
    }

    /// Removes a pending `@extra` waiter (for example, after a request timeout).
    pub fn cancel(&self, extra: &str) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(extra);
        }
    }

    /// Routes an incoming decoded JSON frame either to its matching `@extra` waiter
    /// or to the asynchronous [`TdUpdate`] broadcast stream.
    pub fn dispatch_frame(&self, frame: Value) {
        if let Some(extra) = frame.get("@extra").and_then(Value::as_str) {
            let waiter = self
                .pending
                .lock()
                .ok()
                .and_then(|mut map| map.remove(extra));
            if let Some(tx) = waiter {
                let _ = tx.send(frame);
                return;
            }
        }
        let update = TdUpdate::from_json(frame);
        let _ = self.updates_tx.send(update);
    }

    /// Drops all pending waiters so callers promptly receive [`TdError::TransportClosed`].
    pub fn fail_all(&self) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.clear();
        }
    }

    /// Subscribes to asynchronous [`TdUpdate`] frames routed through this correlator.
    pub fn subscribe(&self) -> broadcast::Receiver<TdUpdate> {
        self.updates_tx.subscribe()
    }

    /// Returns the number of currently in-flight correlated requests.
    pub fn pending_count(&self) -> usize {
        self.pending.lock().map(|map| map.len()).unwrap_or(0)
    }
}

/// Live [`TdTransport`] backed by a dynamically loaded `tdjson` shared library and
/// a single dedicated OS receive thread.
pub struct TdJsonTransport {
    library: Arc<TdJsonLibrary>,
    client_id: i32,
    correlator: Arc<ResponseCorrelator>,
    shutdown: Arc<AtomicBool>,
    request_timeout: Duration,
    recv_thread: Mutex<Option<JoinHandle<()>>>,
}

impl TdJsonTransport {
    /// Creates a new [`TdJsonTransport`] and spawns its single dedicated OS receive thread.
    pub fn new(library: TdJsonLibrary) -> Self {
        Self::with_options(
            library,
            DEFAULT_REQUEST_TIMEOUT,
            DEFAULT_UPDATE_CHANNEL_CAPACITY,
        )
    }

    /// Creates a new [`TdJsonTransport`] with explicit request timeout and update buffer size.
    pub fn with_options(
        library: TdJsonLibrary,
        request_timeout: Duration,
        update_capacity: usize,
    ) -> Self {
        let library = Arc::new(library);
        let client_id = library.create_client_id();
        let correlator = Arc::new(ResponseCorrelator::new(update_capacity));
        let shutdown = Arc::new(AtomicBool::new(false));

        let thread_lib = Arc::clone(&library);
        let thread_correlator = Arc::clone(&correlator);
        let thread_shutdown = Arc::clone(&shutdown);

        let handle = thread::Builder::new()
            .name(format!("homies-tdjson-recv-{client_id}"))
            .spawn(move || {
                debug!(client_id, "tdjson receive thread started");
                while !thread_shutdown.load(Ordering::Acquire) {
                    let Some(raw_frame) = thread_lib.receive(RECEIVE_POLL_TIMEOUT_SECS) else {
                        continue;
                    };
                    match serde_json::from_str::<Value>(&raw_frame) {
                        Ok(value) => {
                            let frame_client = value
                                .get("@client_id")
                                .and_then(Value::as_i64)
                                .map(|id| id as i32);
                            if let Some(cid) = frame_client {
                                if cid != client_id {
                                    trace!(
                                        expected = client_id,
                                        received = cid,
                                        "ignoring tdjson frame for another client_id"
                                    );
                                    continue;
                                }
                            }
                            thread_correlator.dispatch_frame(value);
                        }
                        Err(err) => {
                            warn!(error = %err, "failed to parse incoming tdjson frame");
                        }
                    }
                }
                thread_correlator.fail_all();
                debug!(client_id, "tdjson receive thread stopped");
            })
            .ok();

        Self {
            library,
            client_id,
            correlator,
            shutdown,
            request_timeout,
            recv_thread: Mutex::new(handle),
        }
    }

    /// Returns the underlying TDLib client identifier allocated for this transport.
    pub fn client_id(&self) -> i32 {
        self.client_id
    }

    /// Signals the receive thread to exit and joins it cleanly.
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Release);
        self.correlator.fail_all();
        if let Ok(mut guard) = self.recv_thread.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.join();
            }
        }
    }
}

impl Drop for TdJsonTransport {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[async_trait]
impl TdTransport for TdJsonTransport {
    async fn send_raw(&self, mut request: Value) -> Result<Value, TdError> {
        if self.shutdown.load(Ordering::Acquire) {
            return Err(TdError::TransportClosed);
        }

        let (extra, rx) = self.correlator.register()?;
        if let Some(obj) = request.as_object_mut() {
            obj.insert("@extra".to_string(), Value::String(extra.clone()));
        } else {
            self.correlator.cancel(&extra);
            return Err(TdError::ApiError {
                code: 400,
                message: "TDLib request must be a JSON object".to_string(),
            });
        }

        let serialized = serde_json::to_string(&request)?;
        if let Err(err) = self.library.send(self.client_id, &serialized) {
            self.correlator.cancel(&extra);
            return Err(err);
        }

        match tokio::time::timeout(self.request_timeout, rx).await {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(_)) => Err(TdError::TransportClosed),
            Err(_) => {
                self.correlator.cancel(&extra);
                Err(TdError::Timeout)
            }
        }
    }

    fn subscribe_updates(&self) -> broadcast::Receiver<TdUpdate> {
        self.correlator.subscribe()
    }

    fn execute_sync(&self, request: Value) -> Result<Value, TdError> {
        let serialized = serde_json::to_string(&request)?;
        match self.library.execute(&serialized)? {
            Some(raw) => Ok(serde_json::from_str(&raw)?),
            None => Ok(json!({ "@type": "ok" })),
        }
    }
}
