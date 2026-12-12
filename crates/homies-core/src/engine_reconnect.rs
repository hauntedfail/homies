//! Bounded, jittered WebSocket reconnect loop and drop recovery for gateways.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::sleep;

use crate::engine::HomiesEngine;

/// Bounded reconnect backoff schedule in milliseconds (0.5s -> 1s -> 2s -> 5s -> 15s).
pub const RECONNECT_BACKOFF_MS: [u64; 5] = [500, 1_000, 2_000, 5_000, 15_000];

/// Compute the bounded, jittered reconnect delay for zero-based `attempt` (`jitter_unit` in `0.0..=1.0`).
pub fn reconnect_backoff_delay(attempt: usize, jitter_unit: f64) -> Duration {
    let base_ms = RECONNECT_BACKOFF_MS[attempt.min(RECONNECT_BACKOFF_MS.len() - 1)];
    let clamped = if jitter_unit.is_finite() {
        jitter_unit.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let factor = 0.8 + 0.4 * clamped;
    let ms = ((base_ms as f64) * factor).round().max(1.0) as u64;
    Duration::from_millis(ms)
}

impl HomiesEngine {
    /// Abort and remove any active reconnect loop for `gateway_id`.
    pub(crate) fn cancel_reconnect_loop(&self, gateway_id: &str) {
        let mut guard = self.reconnect_tasks.lock().expect("reconnect_tasks lock");
        if let Some(handle) = guard.remove(gateway_id) {
            handle.abort();
        }
    }

    /// Handle an unexpected WS stream exit: clear session subscriptions and start reconnect.
    pub(crate) async fn on_gateway_ws_dropped(self: &Arc<Self>, gateway_id: &str) {
        {
            let mut conns = self.connections.lock().await;
            let stale = conns
                .get(gateway_id)
                .is_some_and(|conn| !conn.ws.is_connected());
            if stale {
                conns.remove(gateway_id);
            } else if conns.contains_key(gateway_id) {
                return;
            }
        }
        self.mark_gateway_disconnected(gateway_id).await;
        self.emit_state().await;

        let enabled = self
            .fleet
            .lock()
            .expect("fleet lock")
            .find(gateway_id)
            .is_some_and(|ep| ep.enabled);
        if enabled {
            self.spawn_reconnect_loop(gateway_id);
        }
    }

    /// Spawn a bounded jittered reconnect loop if one is not already active for `gateway_id`.
    pub(crate) fn spawn_reconnect_loop(self: &Arc<Self>, gateway_id: &str) {
        let mut guard = self.reconnect_tasks.lock().expect("reconnect_tasks lock");
        if guard
            .get(gateway_id)
            .is_some_and(|handle| !handle.is_finished())
        {
            return;
        }
        let weak = Arc::downgrade(self);
        let gid = gateway_id.to_string();
        let handle = tokio::spawn(async move {
            let mut attempt: usize = 0;
            loop {
                let delay = reconnect_backoff_delay(attempt, rand::random::<f64>());
                sleep(delay).await;
                let Some(engine) = weak.upgrade() else {
                    break;
                };
                let enabled = engine
                    .fleet
                    .lock()
                    .expect("fleet lock")
                    .find(&gid)
                    .is_some_and(|ep| ep.enabled);
                if !enabled {
                    break;
                }
                if engine.state.read().await.locked {
                    continue;
                }
                if engine
                    .connections
                    .lock()
                    .await
                    .get(&gid)
                    .is_some_and(|c| c.ws.is_connected())
                {
                    break;
                }
                match engine.connect_gateway_once(&gid).await {
                    Ok(()) => break,
                    Err(_) => {
                        attempt = attempt.saturating_add(1);
                    }
                }
            }
            if let Some(engine) = weak.upgrade() {
                if let Ok(mut guard) = engine.reconnect_tasks.lock() {
                    guard.remove(&gid);
                }
            }
        });
        guard.insert(gateway_id.to_string(), handle);
    }
}

#[cfg(test)]
#[path = "engine_reconnect_test.rs"]
mod tests;
