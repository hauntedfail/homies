//! macOS native window appearance and per-island Liquid Glass synchronization.
//!
//! On macOS 26+ (Tahoe and newer), each UI island (`rail`, `sidebar`, `stage`,
//! `composer`, `inspector`, `overlay`) is backed by its own `NSGlassEffectView`
//! inside an `NSGlassEffectContainerView` positioned beneath the transparent
//! `WKWebView`. On older macOS releases, `HudWindow` vibrancy is used instead.

use serde::{Deserialize, Serialize};
use tauri::{Runtime, WebviewWindow};

/// Logical DOM bounding rectangle for a single Liquid Glass UI island.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GlassIslandRect {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius: f64,
    pub variant: String,
    pub interactive: bool,
}

/// Platform rendering capabilities reported to the frontend shell.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub os: String,
    pub supports_liquid_glass: bool,
    pub native_mode_default: bool,
}

/// Converts a top-left CSS logical rectangle into a bottom-left AppKit `NSRect`.
pub fn dom_rect_to_appkit_rect(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    container_height: f64,
) -> (f64, f64, f64, f64) {
    let clamped_w = width.max(0.0);
    let clamped_h = height.max(0.0);
    let clamped_x = x.max(0.0);
    let flipped_y = (container_height - y - clamped_h).max(0.0);
    (clamped_x, flipped_y, clamped_w, clamped_h)
}

/// Returns host OS capabilities and whether Native Liquid Glass mode should default on.
pub fn platform_capabilities() -> PlatformCapabilities {
    #[cfg(target_os = "macos")]
    {
        let supports_liquid_glass = macos_impl::supports_liquid_glass();
        PlatformCapabilities {
            os: "macos".to_string(),
            supports_liquid_glass,
            native_mode_default: true,
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        PlatformCapabilities {
            os: std::env::consts::OS.to_string(),
            supports_liquid_glass: false,
            native_mode_default: false,
        }
    }
}

/// Synchronizes native window light/dark appearance with the active UI theme.
pub fn set_window_appearance<R: Runtime>(
    window: &WebviewWindow<R>,
    theme: &str,
) -> Result<(), String> {
    let tauri_theme = if theme == "light" {
        tauri::Theme::Light
    } else {
        tauri::Theme::Dark
    };
    window
        .set_theme(Some(tauri_theme))
        .map_err(|err| err.to_string())?;

    #[cfg(target_os = "macos")]
    {
        let win = window.clone();
        let is_light = theme == "light";
        window
            .run_on_main_thread(move || {
                macos_impl::apply_ns_window_appearance(&win, is_light);
            })
            .map_err(|err| err.to_string())?;
    }

    Ok(())
}

/// Synchronizes per-island native macOS Liquid Glass views with DOM layout bounds.
pub fn sync_glass_islands<R: Runtime>(
    window: &WebviewWindow<R>,
    islands: Vec<GlassIslandRect>,
    theme: String,
    native_mode: bool,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let win = window.clone();
        window
            .run_on_main_thread(move || {
                macos_impl::sync_islands_on_main_thread(&win, &islands, &theme, native_mode);
            })
            .map_err(|err| err.to_string())?;
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, islands, theme, native_mode);
    }

    Ok(())
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use std::collections::HashSet;

    use objc2::rc::Retained;
    use objc2::{msg_send, sel, MainThreadMarker};
    use objc2_app_kit::{
        NSAppKitVersionNumber, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSAutoresizingMaskOptions, NSColor, NSGlassEffectContainerView,
        NSGlassEffectView, NSGlassEffectViewStyle, NSUserInterfaceItemIdentification, NSView,
        NSWindow, NSWindowOrderingMode,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use tracing::debug;

    use super::{dom_rect_to_appkit_rect, GlassIslandRect};

    const MIN_APPKIT_VERSION_LIQUID_GLASS: f64 = 2685.0;
    const GLASS_CONTAINER_ID: &str = "homies-glass-container";
    const ISLAND_ID_PREFIX: &str = "homies-island:";

    pub fn supports_liquid_glass() -> bool {
        unsafe { NSAppKitVersionNumber >= MIN_APPKIT_VERSION_LIQUID_GLASS }
    }

    fn ns_window_ref<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> Option<&NSWindow> {
        let ptr = window.ns_window().ok()?;
        if ptr.is_null() {
            return None;
        }
        Some(unsafe { &*(ptr as *const NSWindow) })
    }

    pub fn apply_ns_window_appearance<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        is_light: bool,
    ) {
        let Some(ns_window) = ns_window_ref(window) else {
            return;
        };
        let appearance_name = unsafe {
            if is_light {
                NSAppearanceNameAqua
            } else {
                NSAppearanceNameDarkAqua
            }
        };
        if let Some(appearance) = NSAppearance::appearanceNamed(appearance_name) {
            ns_window.setAppearance(Some(&appearance));
        }
        ns_window.setOpaque(false);
        let clear = NSColor::clearColor();
        ns_window.setBackgroundColor(Some(&clear));
    }

    fn island_tint_color(theme: &str, variant: &str) -> Retained<NSColor> {
        let is_stage = variant == "stage" || variant == "overlay";
        let (r, g, b, a) = match (theme, is_stage) {
            ("light", true) => (255.0, 255.0, 255.0, 0.16),
            ("light", false) => (255.0, 255.0, 255.0, 0.10),
            ("black", true) => (4.0, 4.0, 6.0, 0.68),
            ("black", false) => (6.0, 6.0, 9.0, 0.50),
            (_, true) => (20.0, 21.0, 27.0, 0.34),
            (_, false) => (20.0, 21.0, 27.0, 0.22),
        };
        NSColor::colorWithRed_green_blue_alpha(r / 255.0, g / 255.0, b / 255.0, a)
    }

    fn view_identifier(view: &NSView) -> Option<String> {
        let id = <NSView as NSUserInterfaceItemIdentification>::identifier(view)?;
        Some(id.to_string())
    }

    fn set_view_identifier(view: &NSView, raw: &str) {
        let ns = NSString::from_str(raw);
        let ident: &objc2_app_kit::NSUserInterfaceItemIdentifier = &ns;
        <NSView as NSUserInterfaceItemIdentification>::setIdentifier(view, Some(ident));
    }

    fn find_glass_container(content_view: &NSView) -> Option<Retained<NSGlassEffectContainerView>> {
        let subviews = content_view.subviews();
        for subview in subviews.iter() {
            if view_identifier(&subview).as_deref() == Some(GLASS_CONTAINER_ID) {
                if let Ok(container) = subview.downcast::<NSGlassEffectContainerView>() {
                    return Some(container);
                }
            }
        }
        None
    }

    fn clear_glass_container(content_view: &NSView) {
        if let Some(container) = find_glass_container(content_view) {
            container.removeFromSuperview();
        }
    }

    fn set_interactive_if_supported(glass_view: &NSGlassEffectView, interactive: bool) {
        let supported: bool =
            unsafe { msg_send![glass_view, respondsToSelector: sel!(setEffectIsInteractive:)] };
        if supported {
            let _: () = unsafe { msg_send![glass_view, setEffectIsInteractive: interactive] };
        }
    }

    pub fn sync_islands_on_main_thread<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        islands: &[GlassIslandRect],
        theme: &str,
        native_mode: bool,
    ) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let Some(ns_window) = ns_window_ref(window) else {
            return;
        };
        let Some(content_view) = ns_window.contentView() else {
            return;
        };

        if !native_mode {
            clear_glass_container(&content_view);
            let _ = window_vibrancy::clear_liquid_glass(window);
            let _ = window_vibrancy::clear_vibrancy(window);
            return;
        }

        if !supports_liquid_glass() {
            clear_glass_container(&content_view);
            if let Err(err) = window_vibrancy::apply_vibrancy(
                window,
                window_vibrancy::NSVisualEffectMaterial::HudWindow,
                None,
                Some(16.0),
            ) {
                debug!(error = %err, "macOS HudWindow vibrancy fallback unavailable");
            }
            return;
        }

        let _ = window_vibrancy::clear_liquid_glass(window);
        let _ = window_vibrancy::clear_vibrancy(window);

        let bounds = content_view.bounds();
        let container = match find_glass_container(&content_view) {
            Some(existing) => {
                existing.setFrame(bounds);
                existing
            }
            None => {
                let created = NSGlassEffectContainerView::initWithFrame(mtm.alloc(), bounds);
                set_view_identifier(created.as_ref(), GLASS_CONTAINER_ID);
                created.setSpacing(10.0);
                created.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                let host = NSView::initWithFrame(mtm.alloc(), bounds);
                host.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                created.setContentView(Some(&host));
                content_view.addSubview_positioned_relativeTo(
                    created.as_ref(),
                    NSWindowOrderingMode::Below,
                    None,
                );
                created
            }
        };

        let host_view = match container.contentView() {
            Some(host) => host,
            None => {
                let host = NSView::initWithFrame(mtm.alloc(), bounds);
                host.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                container.setContentView(Some(&host));
                host
            }
        };
        host_view.setFrame(container.bounds());

        let mut wanted_ids = HashSet::with_capacity(islands.len());
        let existing_subviews = host_view.subviews();

        for island in islands {
            if island.width < 2.0 || island.height < 2.0 {
                continue;
            }
            let ident_str = format!("{ISLAND_ID_PREFIX}{}", island.id);
            wanted_ids.insert(ident_str.clone());

            let (ax, ay, aw, ah) = dom_rect_to_appkit_rect(
                island.x,
                island.y,
                island.width,
                island.height,
                bounds.size.height,
            );
            let frame = NSRect::new(NSPoint::new(ax, ay), NSSize::new(aw, ah));

            let existing = existing_subviews.iter().find_map(|sub| {
                if view_identifier(&sub).as_deref() == Some(ident_str.as_str()) {
                    sub.downcast::<NSGlassEffectView>().ok()
                } else {
                    None
                }
            });

            let glass_view = match existing {
                Some(view) => {
                    view.setFrame(frame);
                    view
                }
                None => {
                    let created = NSGlassEffectView::initWithFrame(mtm.alloc(), frame);
                    set_view_identifier(created.as_ref(), &ident_str);
                    host_view.addSubview(created.as_ref());
                    created
                }
            };

            let style = if island.variant == "composer" || island.variant == "pill" {
                NSGlassEffectViewStyle::Clear
            } else {
                NSGlassEffectViewStyle::Regular
            };
            glass_view.setStyle(style);
            glass_view.setCornerRadius(island.radius);
            let tint = island_tint_color(theme, &island.variant);
            glass_view.setTintColor(Some(&tint));
            set_interactive_if_supported(&glass_view, island.interactive);
        }

        for sub in host_view.subviews().iter() {
            if let Some(ident) = view_identifier(&sub) {
                if ident.starts_with(ISLAND_ID_PREFIX) && !wanted_ids.contains(&ident) {
                    sub.removeFromSuperview();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dom_rect_to_appkit_rect;

    #[test]
    fn converts_top_left_dom_rect_to_bottom_left_appkit_rect() {
        let (x, y, w, h) = dom_rect_to_appkit_rect(12.0, 40.0, 300.0, 760.0, 820.0);
        assert_eq!((x, y, w, h), (12.0, 20.0, 300.0, 760.0));
    }

    #[test]
    fn clamps_negative_coordinates_and_dimensions() {
        let (x, y, w, h) = dom_rect_to_appkit_rect(-4.0, 800.0, -10.0, 50.0, 820.0);
        assert_eq!((x, y, w, h), (0.0, 0.0, 0.0, 50.0));
    }
}
