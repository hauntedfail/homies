//! Platform-specific native window glass and backdrop effects.
//!
//! - macOS 26+: native Liquid Glass via `apply_liquid_glass`, falling back to
//!   `NSVisualEffectMaterial::HudWindow` vibrancy on older macOS releases.
//! - Windows 11: native Mica (`apply_mica`) only, avoiding legacy slow backdrops.
//! - Other platforms: clean no-op.

use tauri::{Runtime, WebviewWindow};
use tracing::debug;

/// Applies the platform-native translucent glass backdrop to `window`.
pub fn apply_window_vibrancy<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        let glass_options = window_vibrancy::LiquidGlassOptions::new(
            window_vibrancy::NSGlassEffectViewStyle::Regular,
        )
        .radius(16.0);
        if let Err(glass_err) = window_vibrancy::apply_liquid_glass(window, glass_options) {
            debug!(
                error = %glass_err,
                "macOS Liquid Glass unavailable; falling back to NSVisualEffectMaterial::HudWindow"
            );
            if let Err(vib_err) = window_vibrancy::apply_vibrancy(
                window,
                window_vibrancy::NSVisualEffectMaterial::HudWindow,
                None,
                Some(16.0),
            ) {
                debug!(error = %vib_err, "macOS vibrancy backdrop unavailable on this host");
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Err(err) = window_vibrancy::apply_mica(window, Some(true)) {
            debug!(error = %err, "Windows 11 Mica backdrop unavailable on this host");
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = window;
    }
}
