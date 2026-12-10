//! Pure macOS Liquid Glass geometry, preference, and tint policy helpers.

use serde::{Deserialize, Serialize};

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

/// Live macOS 27 Liquid Glass and accessibility environment preferences.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct GlassEnvironment {
    pub tint_amount: f64,
    pub reduce_transparency: bool,
    pub supports_liquid_glass: bool,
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

/// Returns whether a glass island should use `Clear` vs `Regular` glass style.
pub fn prefers_clear_glass_style(
    variant: &str,
    tint_amount: f64,
    reduce_transparency: bool,
) -> bool {
    if reduce_transparency {
        return false;
    }
    let is_clear_candidate = matches!(variant, "window-controls" | "rail" | "composer" | "pill");
    is_clear_candidate && tint_amount < 0.35
}

/// Computes optional RGBA tint for an `NSGlassEffectView`.
///
/// Never uses pure white `(255, 255, 255)` fills, and returns `None` tint
/// for dark/light themes when macOS 27 `NSGlassTintAmount` is near `0.0`
/// so hardware optical refraction stays unclouded.
pub fn compute_glass_tint_rgba(
    theme: &str,
    variant: &str,
    tint_amount: f64,
    reduce_transparency: bool,
) -> Option<(f64, f64, f64, f64)> {
    let is_stage = variant == "stage" || variant == "overlay";
    if reduce_transparency {
        return Some(match theme {
            "light" => (235.0, 236.0, 240.0, 0.92),
            "black" => (5.0, 5.0, 7.0, 0.96),
            _ => (22.0, 23.0, 29.0, 0.94),
        });
    }
    let t = tint_amount.clamp(0.0, 1.0);
    if t < 0.05 && theme != "black" {
        return None;
    }
    Some(match theme {
        "light" => {
            let alpha = if is_stage {
                0.04 + t * 0.24
            } else {
                0.02 + t * 0.16
            };
            (238.0, 239.0, 243.0, alpha)
        }
        "black" => {
            let alpha = if is_stage {
                0.38 + t * 0.48
            } else {
                0.28 + t * 0.44
            };
            (4.0, 4.0, 6.0, alpha)
        }
        _ => {
            let alpha = if is_stage {
                0.08 + t * 0.40
            } else {
                0.04 + t * 0.28
            };
            (18.0, 19.0, 24.0, alpha)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{compute_glass_tint_rgba, dom_rect_to_appkit_rect, prefers_clear_glass_style};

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

    #[test]
    fn pure_clear_tint_is_none_at_zero_for_dark_and_light_and_never_pure_white() {
        assert_eq!(compute_glass_tint_rgba("dark", "sidebar", 0.0, false), None);
        assert_eq!(compute_glass_tint_rgba("light", "stage", 0.02, false), None);

        let light = compute_glass_tint_rgba("light", "stage", 0.6, false).expect("light tint");
        assert!(light.0 < 255.0 && light.1 < 255.0 && light.2 < 255.0);

        let black = compute_glass_tint_rgba("black", "stage", 0.0, false).expect("black tint");
        assert!(black.3 >= 0.35);

        let reduced =
            compute_glass_tint_rgba("dark", "composer", 0.0, true).expect("reduced transparency");
        assert!(reduced.3 > 0.90);
    }

    #[test]
    fn clear_glass_style_switches_with_tint_amount_and_accessibility() {
        assert!(prefers_clear_glass_style("window-controls", 0.0, false));
        assert!(prefers_clear_glass_style("composer", 0.25, false));
        assert!(!prefers_clear_glass_style("composer", 0.5, false));
        assert!(!prefers_clear_glass_style("window-controls", 0.0, true));
        assert!(!prefers_clear_glass_style("sidebar", 0.0, false));
    }
}
