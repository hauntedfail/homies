# Homies Brand Mark

## Overview

The Homies mark is a golden smiling face with a raised, heavily ringed fist at its lower right: a
"homie" in the hip-hop sense, iced out. The name comes from hip-hop slang, so the character wears a
diamond chain and silver signet rings rather than reading as a generic smiley.

It is one self-contained 512x512 vector master (`viewBox="0 0 48 48"`, embedded gradients, no external
references) rendered on an opaque white plate because the app icon ships that way.

## Rendering language

The face follows Apple's emoji construction, not the flat Neo-Noto one:

- No outlines anywhere. Form comes from gradient, rim hue shift and specular shape only.
- A hue-shifting rim band (`#FFAA14`/`#FFDF1E` top, `#D76D00`/`#E98E06` sides, `#CB6C03`/`#D67B05`
  bottom) over a lemon-to-orange body (`#FFFCC4` down to `#DE8609`).
- A crescent gloss cap capped at `#FFFEE6`, never pure white, inset from the rim.
- Brown eyes (`#A66707`, dark top edge `#592501`, no catchlight), a half-moon mouth with a teeth band
  and a brown cavity.

## Jewellery

- **Chain:** eleven overlapping links bending along the drape, the pavé field built as three rows of
  round stones (radius 0.15) on a `#342724` bed, near-white metal (`#E9E4E2` to `#FFFFFF`) with shading
  only on the lower edge and end caps, two four-point sparkles, and a soft contact shadow on the face.
- **Rings:** three fingers plus the thumb, staggered, 1.9-2.3 units tall with 0.3-0.4 units of overhang
  past the finger. Flat outer face with a straight side wall, a `#FDFBF8` inner-edge line and a bore
  sliver, a `#130D08` recessed channel, and a raised flared cross with a bead centre; the widest band
  carries an overhanging signet face. Warm bimodal metal ramp `#FDFBF8` / `#F1EBE4` / `#CEC8BE` /
  `#93887C` / `#3F3933` / `#29231D`, hard specular streaks only on rim crests and the bore.
- Motifs are generic. No brand name or wordmark is drawn.

Reference photograph for the ring construction (product shot, not bundled in the app):
[assets/brand/refs/ring-reference.jpg](../assets/brand/refs/ring-reference.jpg).

## Single Source of Truth

- Source asset: [assets/brand/homies-logo.svg](../assets/brand/homies-logo.svg)

All raster and bundled desktop icons are derived from this SVG. Do not edit binary icon files under
`apps/desktop/src-tauri/icons/` by hand.

## Regenerating Desktop Icons

Run the icon pipeline from any working directory:

```bash
bash scripts/build-icons.sh
```

Required local tools:

- `rsvg-convert` (`librsvg`) — renders every PNG onto an opaque white (`#FFFFFF`) plate via
  `--background-color=white` (do not render the SVG through ImageMagick directly). Each PNG is then
  re-encoded as 8-bit RGBA, because Tauri's `generate_context!` rejects bundle icons that are not RGBA.
- `magick` (ImageMagick 7) — builds the multi-resolution Windows `.ico` from the 1024x1024 rendered master
- `iconutil` (macOS) — packages the 10-image `AppIcon.iconset` into `icon.icns`

## Tauri Bundle Icons

`bundle.icon` in [apps/desktop/src-tauri/tauri.conf.json](../apps/desktop/src-tauri/tauri.conf.json)
consumes these five files from `apps/desktop/src-tauri/icons/`:

- `icons/32x32.png` — 32x32 PNG
- `icons/128x128.png` — 128x128 PNG
- `icons/128x128@2x.png` — 256x256 HiDPI PNG
- `icons/icon.icns` — macOS icon bundle (16x16 through 512x512@2x)
- `icons/icon.ico` — Windows 32-bit multi-size icon (16, 32, 48, 64, 128, and 256 px)

[scripts/build-icons.sh](../scripts/build-icons.sh) also writes `apps/desktop/src-tauri/icons/icon.png`
(1024x1024 PNG) alongside the five `bundle.icon` files.
