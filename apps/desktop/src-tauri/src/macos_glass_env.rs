//! AppKit window appearance and macOS 27 Liquid Glass environment readers.

use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSAppKitVersionNumber, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
    NSAppearanceNameDarkAqua, NSColor, NSUserInterfaceItemIdentification, NSView, NSWindow,
    NSWorkspace,
};
use objc2_foundation::{NSString, NSUserDefaults};

use crate::macos_glass_policy::GlassEnvironment;

const MIN_APPKIT_VERSION_LIQUID_GLASS: f64 = 2685.0;

pub fn supports_liquid_glass() -> bool {
    unsafe { NSAppKitVersionNumber >= MIN_APPKIT_VERSION_LIQUID_GLASS }
}

pub fn read_glass_environment() -> GlassEnvironment {
    GlassEnvironment {
        tint_amount: read_glass_tint_amount(),
        reduce_transparency: read_reduce_transparency(),
        supports_liquid_glass: supports_liquid_glass(),
    }
}

fn read_glass_tint_amount() -> f64 {
    let defaults = NSUserDefaults::standardUserDefaults();
    let key = NSString::from_str("NSGlassTintAmount");
    if defaults.objectForKey(&key).is_some() {
        defaults.doubleForKey(&key).clamp(0.0, 1.0)
    } else {
        0.35
    }
}

fn read_reduce_transparency() -> bool {
    let workspace = NSWorkspace::sharedWorkspace();
    let supported: bool = unsafe {
        msg_send![
            &*workspace,
            respondsToSelector: sel!(accessibilityDisplayShouldReduceTransparency)
        ]
    };
    if !supported {
        return false;
    }
    unsafe { msg_send![&*workspace, accessibilityDisplayShouldReduceTransparency] }
}

pub fn ns_window_ref<R: tauri::Runtime>(window: &tauri::WebviewWindow<R>) -> Option<&NSWindow> {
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

pub fn view_identifier(view: &NSView) -> Option<String> {
    let id = <NSView as NSUserInterfaceItemIdentification>::identifier(view)?;
    Some(id.to_string())
}

pub fn set_view_identifier(view: &NSView, raw: &str) {
    let ns = NSString::from_str(raw);
    let ident: &objc2_app_kit::NSUserInterfaceItemIdentifier = &ns;
    <NSView as NSUserInterfaceItemIdentification>::setIdentifier(view, Some(ident));
}
