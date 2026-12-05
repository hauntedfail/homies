//! Hardened Tauri v2 desktop shell bridging Homies' UI to `homies-core`.

pub mod config;
pub mod ipc;
pub mod runtime;
pub mod vibrancy;

use std::sync::Arc;

use tauri::{Manager, RunEvent};
use tracing::{error, info, warn};

use crate::config::ShellConfig;
use crate::ipc::{homies_dispatch, homies_snapshot, spawn_event_forwarder, ShellState};
use crate::runtime::EngineRuntime;
use crate::vibrancy::apply_window_vibrancy;

/// Builds and launches the hardened Homies Tauri v2 desktop application.
pub fn run() {
    let config = match ShellConfig::load_default() {
        Ok(cfg) => cfg,
        Err(err) => {
            error!(error = %err, "failed to load Homies desktop shell configuration");
            return;
        }
    };

    let runtime = match EngineRuntime::bootstrap(&config) {
        Ok(rt) => Arc::new(rt),
        Err(err) => {
            error!(error = %err, "failed to initialize Homies desktop engine runtime");
            return;
        }
    };

    let exit_runtime = Arc::clone(&runtime);
    let setup_runtime = Arc::clone(&runtime);
    let state = ShellState::new(runtime, config);

    let app = match tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![homies_snapshot, homies_dispatch])
        .setup(move |app| {
            if let Some(main_window) = app.get_webview_window("main") {
                apply_window_vibrancy(&main_window);
            } else {
                warn!("main webview window not found during shell setup");
            }
            let _forwarder = spawn_event_forwarder(app.handle().clone(), Arc::clone(&setup_runtime));
            info!(mode = setup_runtime.mode_label(), "Homies desktop shell initialized");
            Ok(())
        })
        .build(tauri::generate_context!())
    {
        Ok(app) => app,
        Err(err) => {
            error!(error = %err, "failed to build Homies Tauri application");
            return;
        }
    };

    app.run(move |_app_handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            let rt = Arc::clone(&exit_runtime);
            tauri::async_runtime::block_on(async move {
                match rt.lock_and_purge_on_exit().await {
                    Ok(purged) => {
                        info!(purged, "locked Homies engine and purged encrypted media vault on exit");
                    }
                    Err(err) => {
                        warn!(error = %err, "failed to purge media vault during application exit");
                    }
                }
            });
        }
    });
}
