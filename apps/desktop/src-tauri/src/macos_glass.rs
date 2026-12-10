//! macOS native window appearance and multi-layer Apple Liquid Glass synchronization.
//!
//! Stacks pure uncolored Apple `NSGlassEffectView` surfaces on top of the
//! window's own Layer-0 `NSGlassEffectView` (`window_vibrancy::apply_liquid_glass`):
//! Layer 0 (window bed) -> Layer 1 (primary islands) -> Layer 2 (nested active tabs,
//! active chat rows, bubbles, composer) -> Layer 3 (popovers & modal sheets),
//! strictly beneath the transparent `WKWebView`.

use tauri::{Runtime, WebviewWindow};

pub use crate::macos_glass_policy::{
    dom_rect_to_appkit_rect, prefers_clear_glass_style, GlassEnvironment, GlassIslandRect,
    PlatformCapabilities,
};

/// Returns host OS capabilities and whether Native Liquid Glass mode should default on.
pub fn platform_capabilities() -> PlatformCapabilities {
    #[cfg(target_os = "macos")]
    {
        PlatformCapabilities {
            os: "macos".to_string(),
            supports_liquid_glass: crate::macos_glass_env::supports_liquid_glass(),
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

/// Reads the live macOS Liquid Glass tint and accessibility preferences.
pub fn read_glass_environment() -> GlassEnvironment {
    #[cfg(target_os = "macos")]
    {
        crate::macos_glass_env::read_glass_environment()
    }

    #[cfg(not(target_os = "macos"))]
    {
        GlassEnvironment {
            tint_amount: 0.35,
            reduce_transparency: false,
            supports_liquid_glass: false,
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
                crate::macos_glass_env::apply_ns_window_appearance(&win, is_light);
            })
            .map_err(|err| err.to_string())?;
    }

    Ok(())
}

/// Synchronizes stacked per-island native macOS Liquid Glass views with DOM layout bounds.
pub fn sync_glass_islands<R: Runtime>(
    window: &WebviewWindow<R>,
    islands: Vec<GlassIslandRect>,
    theme: String,
    native_mode: bool,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = &theme;
        let win = window.clone();
        window
            .run_on_main_thread(move || {
                macos_impl::sync_islands_on_main_thread(&win, &islands, native_mode);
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
        NSAutoresizingMaskOptions, NSColor, NSGlassEffectContainerView, NSGlassEffectView,
        NSGlassEffectViewStyle, NSView, NSWindowOrderingMode,
    };
    use objc2_foundation::{NSInteger, NSPoint, NSRect, NSSize};
    use tracing::debug;

    use super::{
        dom_rect_to_appkit_rect, prefers_clear_glass_style, GlassEnvironment, GlassIslandRect,
    };
    use crate::macos_glass_env::{
        ns_window_ref, read_glass_environment, set_view_identifier, supports_liquid_glass,
        view_identifier,
    };

    const WINDOW_GLASS_TAG: NSInteger = 96945937;
    const LAYER_CONTAINER_IDS: [&str; 3] = [
        "homies-glass-layer-1",
        "homies-glass-layer-2",
        "homies-glass-layer-3",
    ];
    const LAYER_SPACINGS: [f64; 3] = [8.0, 4.0, 0.0];
    const ISLAND_ID_PREFIX: &str = "homies-island:";

    fn find_layer_container(
        content_view: &NSView,
        ident: &str,
    ) -> Option<Retained<NSGlassEffectContainerView>> {
        for subview in content_view.subviews().iter() {
            if view_identifier(&subview).as_deref() == Some(ident) {
                if let Ok(container) = subview.downcast::<NSGlassEffectContainerView>() {
                    return Some(container);
                }
            }
        }
        None
    }

    fn clear_glass_layers(content_view: &NSView) {
        for ident in LAYER_CONTAINER_IDS {
            if let Some(container) = find_layer_container(content_view, ident) {
                container.removeFromSuperview();
            }
        }
    }

    fn ensure_window_glass<R: tauri::Runtime>(
        window: &tauri::WebviewWindow<R>,
        content_view: &NSView,
        env: &GlassEnvironment,
    ) -> Option<Retained<NSView>> {
        let use_clear =
            prefers_clear_glass_style("window", 0, env.tint_amount, env.reduce_transparency);
        let style = if use_clear {
            NSGlassEffectViewStyle::Clear
        } else {
            NSGlassEffectViewStyle::Regular
        };

        if let Some(existing) = content_view.viewWithTag(WINDOW_GLASS_TAG) {
            existing.setFrame(content_view.bounds());
            let style_raw: NSInteger = style.0;
            let nil_color: Option<&NSColor> = None;
            let _: () = unsafe { msg_send![&*existing, setStyle: style_raw] };
            let _: () = unsafe { msg_send![&*existing, setTintColor: nil_color] };
            return Some(existing);
        }

        let vibr_style = if use_clear {
            window_vibrancy::NSGlassEffectViewStyle::Clear
        } else {
            window_vibrancy::NSGlassEffectViewStyle::Regular
        };
        let opts = window_vibrancy::LiquidGlassOptions::new(vibr_style).radius(20.0);
        if let Err(err) = window_vibrancy::apply_liquid_glass(window, opts) {
            debug!(error = %err, "window-level Liquid Glass unavailable");
        }
        content_view.viewWithTag(WINDOW_GLASS_TAG)
    }

    fn ensure_host_view(
        mtm: MainThreadMarker,
        bounds: NSRect,
        existing: Option<Retained<NSView>>,
    ) -> Retained<NSView> {
        let host = existing.unwrap_or_else(|| {
            let v = NSView::initWithFrame(mtm.alloc(), bounds);
            v.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewWidthSizable
                    | NSAutoresizingMaskOptions::ViewHeightSizable,
            );
            v
        });
        host.setFrame(bounds);
        host
    }

    fn ensure_layer_container(
        mtm: MainThreadMarker,
        content_view: &NSView,
        ident: &str,
        spacing: f64,
        below_anchor: Option<&NSView>,
    ) -> Retained<NSGlassEffectContainerView> {
        let bounds = content_view.bounds();
        let container = match find_layer_container(content_view, ident) {
            Some(existing) => {
                existing.setFrame(bounds);
                existing
            }
            None => {
                let created = NSGlassEffectContainerView::initWithFrame(mtm.alloc(), bounds);
                set_view_identifier(created.as_ref(), ident);
                created.setSpacing(spacing);
                created.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable
                        | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                let host = ensure_host_view(mtm, bounds, None);
                created.setContentView(Some(&host));
                if let Some(anchor) = below_anchor {
                    content_view.addSubview_positioned_relativeTo(
                        created.as_ref(),
                        NSWindowOrderingMode::Above,
                        Some(anchor),
                    );
                } else {
                    content_view.addSubview_positioned_relativeTo(
                        created.as_ref(),
                        NSWindowOrderingMode::Below,
                        None,
                    );
                }
                created
            }
        };
        let host = ensure_host_view(mtm, container.bounds(), container.contentView());
        if container.contentView().is_none() {
            container.setContentView(Some(&host));
        }
        container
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
            clear_glass_layers(&content_view);
            let _ = window_vibrancy::clear_liquid_glass(window);
            let _ = window_vibrancy::clear_vibrancy(window);
            return;
        }

        if !supports_liquid_glass() {
            clear_glass_layers(&content_view);
            if let Err(err) = window_vibrancy::apply_vibrancy(
                window,
                window_vibrancy::NSVisualEffectMaterial::HudWindow,
                None,
                Some(20.0),
            ) {
                debug!(error = %err, "macOS HudWindow vibrancy fallback unavailable");
            }
            return;
        }

        let _ = window_vibrancy::clear_vibrancy(window);
        let env = read_glass_environment();
        let window_glass = ensure_window_glass(window, &content_view, &env);

        let l1 = ensure_layer_container(
            mtm,
            &content_view,
            LAYER_CONTAINER_IDS[0],
            LAYER_SPACINGS[0],
            window_glass.as_deref(),
        );
        let l2 = ensure_layer_container(
            mtm,
            &content_view,
            LAYER_CONTAINER_IDS[1],
            LAYER_SPACINGS[1],
            Some(l1.as_ref()),
        );
        let l3 = ensure_layer_container(
            mtm,
            &content_view,
            LAYER_CONTAINER_IDS[2],
            LAYER_SPACINGS[2],
            Some(l2.as_ref()),
        );
        let hosts = [
            l1.contentView().expect("layer1 host"),
            l2.contentView().expect("layer2 host"),
            l3.contentView().expect("layer3 host"),
        ];

        let bounds = content_view.bounds();
        let mut wanted_per_layer: [HashSet<String>; 3] =
            [HashSet::new(), HashSet::new(), HashSet::new()];

        for island in islands {
            if island.width < 2.0 || island.height < 2.0 {
                continue;
            }
            let layer_idx = island.layer.clamp(1, 3) as usize - 1;
            let host_view = &hosts[layer_idx];
            let ident_str = format!("{ISLAND_ID_PREFIX}{}", island.id);
            wanted_per_layer[layer_idx].insert(ident_str.clone());

            let (ax, ay, aw, ah) = dom_rect_to_appkit_rect(
                island.x,
                island.y,
                island.width,
                island.height,
                bounds.size.height,
            );
            let frame = NSRect::new(NSPoint::new(ax, ay), NSSize::new(aw, ah));

            let existing = host_view.subviews().iter().find_map(|sub| {
                (view_identifier(&sub).as_deref() == Some(ident_str.as_str()))
                    .then(|| sub.downcast::<NSGlassEffectView>().ok())
                    .flatten()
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

            let use_clear = prefers_clear_glass_style(
                &island.variant,
                island.layer,
                env.tint_amount,
                env.reduce_transparency,
            );
            glass_view.setStyle(if use_clear {
                NSGlassEffectViewStyle::Clear
            } else {
                NSGlassEffectViewStyle::Regular
            });
            glass_view.setCornerRadius(island.radius);
            glass_view.setTintColor(None);
            set_interactive_if_supported(&glass_view, island.interactive);
        }

        for (layer_idx, host_view) in hosts.iter().enumerate() {
            for sub in host_view.subviews().iter() {
                if let Some(ident) = view_identifier(&sub) {
                    if ident.starts_with(ISLAND_ID_PREFIX)
                        && !wanted_per_layer[layer_idx].contains(&ident)
                    {
                        sub.removeFromSuperview();
                    }
                }
            }
        }
    }
}
