//! Thin Tauri v2 IPC command handlers and `CoreEvent` broadcast forwarder.

use std::path::PathBuf;
use std::sync::Arc;

use homies_core::{AppStateSnapshot, CoreCommand, CoreEvent};
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::broadcast::error::RecvError;
use tracing::{debug, info, warn};

use crate::config::ShellConfig;
use crate::runtime::EngineRuntime;
use crate::vibrancy::apply_window_vibrancy;

/// Tauri event channel name matching `apps/desktop/ui/src/ipc/bridge.ts`.
pub const CORE_EVENT_CHANNEL: &str = "homies://event";

/// Builds a deterministic, Tauri-safe window label matching `capabilities/chat-window.json` (`chat-*`).
pub fn floating_window_label(chat_id: i64) -> String {
    if chat_id < 0 {
        format!("chat-n{}", chat_id.unsigned_abs())
    } else {
        format!("chat-{chat_id}")
    }
}

/// Managed Tauri application state bridging IPC commands to [`EngineRuntime`].
pub struct ShellState {
    runtime: Arc<EngineRuntime>,
    config: ShellConfig,
}

impl ShellState {
    /// Creates a new [`ShellState`] around the initialized [`EngineRuntime`] and [`ShellConfig`].
    pub fn new(runtime: Arc<EngineRuntime>, config: ShellConfig) -> Self {
        Self { runtime, config }
    }

    /// Returns a cloned [`Arc`] handle to the active [`EngineRuntime`].
    pub fn runtime(&self) -> Arc<EngineRuntime> {
        Arc::clone(&self.runtime)
    }

    /// Borrows the resolved desktop [`ShellConfig`].
    pub fn config(&self) -> &ShellConfig {
        &self.config
    }
}

/// Returns the current immutable [`AppStateSnapshot`] to the webview frontend.
#[tauri::command]
pub async fn homies_snapshot(state: State<'_, ShellState>) -> Result<AppStateSnapshot, String> {
    Ok(state.runtime().snapshot().await)
}

/// Dispatches a typed [`CoreCommand`] into [`EngineRuntime`] without duplicating domain logic.
#[tauri::command]
pub async fn homies_dispatch(
    state: State<'_, ShellState>,
    command: CoreCommand,
) -> Result<(), String> {
    state
        .runtime()
        .dispatch(command)
        .await
        .map(|_| ())
        .map_err(|err| err.to_string())
}

/// Returns decrypted raw bytes of a Secret Chat vaulted media entry without touching plaintext disk.
#[tauri::command]
pub fn homies_read_secret_media(
    state: State<'_, ShellState>,
    chat_id: i64,
    media_id: String,
) -> Result<tauri::ipc::Response, String> {
    state
        .runtime()
        .read_secret_media(chat_id, &media_id)
        .map(tauri::ipc::Response::new)
        .map_err(|err| err.to_string())
}

/// Opens (or focuses) an independent Floating Chat Window for a specific conversation.
#[tauri::command]
pub fn homies_open_chat_window(
    app: AppHandle,
    chat_id: i64,
    title: String,
) -> Result<String, String> {
    let label = floating_window_label(chat_id);
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.unminimize();
        let _ = existing.show();
        existing.set_focus().map_err(|err| err.to_string())?;
        return Ok(label);
    }

    let trimmed = title.trim();
    let window_title = if trimmed.is_empty() {
        format!("Homies — Chat {chat_id}")
    } else {
        format!("{trimmed} — Homies")
    };
    let url = WebviewUrl::App(PathBuf::from(format!(
        "index.html?window=chat&chatId={chat_id}"
    )));
    let window = WebviewWindowBuilder::new(&app, &label, url)
        .title(window_title)
        .inner_size(540.0, 740.0)
        .min_inner_size(380.0, 480.0)
        .transparent(true)
        .decorations(true)
        .resizable(true)
        .build()
        .map_err(|err| err.to_string())?;

    apply_window_vibrancy(&window);
    info!(label = %label, chat_id, "opened detached floating chat window");
    Ok(label)
}

/// Toggles Always-on-Top pinning for the calling desktop window (used by Floating Chat Windows).
#[tauri::command]
pub fn homies_set_window_always_on_top(
    window: WebviewWindow,
    always_on_top: bool,
) -> Result<(), String> {
    window
        .set_always_on_top(always_on_top)
        .map_err(|err| err.to_string())
}

/// Brings the primary Homies window back to focus from a detached Floating Chat Window.
#[tauri::command]
pub fn homies_focus_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        main.set_focus().map_err(|err| err.to_string())?;
    }
    Ok(())
}

/// Spawns a background task forwarding every [`CoreEvent`] to the Tauri `"homies://event"` channel.
pub fn spawn_event_forwarder<R: Runtime>(
    app_handle: AppHandle<R>,
    runtime: Arc<EngineRuntime>,
) -> tauri::async_runtime::JoinHandle<()> {
    let mut rx = runtime.subscribe();
    let mode = runtime.mode_label().to_string();
    let offline_reason = runtime.offline_reason().map(ToOwned::to_owned);

    tauri::async_runtime::spawn(async move {
        let startup_event = CoreEvent::CommandAck {
            command: "runtime_bootstrap".to_string(),
            correlation_id: "shell-bootstrap".to_string(),
            detail: json!({
                "mode": mode,
                "offline_reason": offline_reason,
            }),
        };
        if let Err(err) = app_handle.emit(CORE_EVENT_CHANNEL, &startup_event) {
            warn!(error = %err, "failed to emit shell bootstrap status event");
        }

        loop {
            match rx.recv().await {
                Ok(event) => {
                    if let Err(err) = app_handle.emit(CORE_EVENT_CHANNEL, &event) {
                        warn!(error = %err, "failed to forward CoreEvent over Tauri IPC");
                    }
                }
                Err(RecvError::Lagged(skipped)) => {
                    warn!(skipped, "Tauri IPC event forwarder lagged behind CoreEvent stream");
                }
                Err(RecvError::Closed) => {
                    debug!("CoreEvent broadcast closed; stopping Tauri IPC event forwarder");
                    break;
                }
            }
        }
    })
}
