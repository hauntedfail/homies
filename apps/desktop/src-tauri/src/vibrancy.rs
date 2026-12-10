//! Platform-specific native window glass and backdrop effects.
//!
//! - macOS 26+: native Liquid Glass via `apply_liquid_glass`, falling back to
//!   `NSVisualEffectMaterial::HudWindow` vibrancy on older macOS releases.
//! - Windows 11 (`build >= 22000`): native DWM Mica (`apply_mica(window, Some(true))`).
//! - Windows 10 (`build < 22000`): Acrylic backdrop with blur fallback.
//! - Other platforms: clean no-op.

use tauri::{Runtime, WebviewWindow};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tracing::debug;

#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
enum WindowsBackdrop {
    Mica,
    Acrylic,
}

#[cfg(any(windows, test))]
fn windows_backdrop(build: u32) -> WindowsBackdrop {
    if build >= 22000 {
        WindowsBackdrop::Mica
    } else {
        WindowsBackdrop::Acrylic
    }
}

/// Applies the platform-native translucent glass backdrop to `window`.
pub fn apply_window_vibrancy<R: Runtime>(window: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        let glass_options = window_vibrancy::LiquidGlassOptions::new(
            window_vibrancy::NSGlassEffectViewStyle::Regular,
        )
        .radius(20.0);
        if let Err(glass_err) = window_vibrancy::apply_liquid_glass(window, glass_options) {
            debug!(
                error = %glass_err,
                "macOS Liquid Glass unavailable; falling back to NSVisualEffectMaterial::HudWindow"
            );
            if let Err(vib_err) = window_vibrancy::apply_vibrancy(
                window,
                window_vibrancy::NSVisualEffectMaterial::HudWindow,
                None,
                Some(20.0),
            ) {
                debug!(error = %vib_err, "macOS vibrancy backdrop unavailable on this host");
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let build = windows_version::OsVersion::current().build;
        match windows_backdrop(build) {
            WindowsBackdrop::Mica => {
                if let Err(err) = window_vibrancy::apply_mica(window, Some(true)) {
                    debug!(
                        error = %err,
                        build,
                        "Windows 11 Mica backdrop unavailable on this host"
                    );
                }
            }
            WindowsBackdrop::Acrylic => {
                let tint = Some((16, 16, 16, 184));
                if let Err(acrylic_err) = window_vibrancy::apply_acrylic(window, tint) {
                    debug!(
                        error = %acrylic_err,
                        build,
                        "Windows 10 Acrylic backdrop unavailable; falling back to blur"
                    );
                    if let Err(blur_err) = window_vibrancy::apply_blur(window, tint) {
                        debug!(
                            error = %blur_err,
                            build,
                            "Windows 10 blur backdrop unavailable on this host"
                        );
                    }
                }
            }
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = window;
    }
}

#[cfg(test)]
mod tests {
    use super::{windows_backdrop, WindowsBackdrop};

    #[test]
    fn selects_mica_from_the_first_windows_11_build() {
        assert_eq!(windows_backdrop(19045), WindowsBackdrop::Acrylic);
        assert_eq!(windows_backdrop(21999), WindowsBackdrop::Acrylic);
        assert_eq!(windows_backdrop(22000), WindowsBackdrop::Mica);
        assert_eq!(windows_backdrop(26100), WindowsBackdrop::Mica);
    }
}
