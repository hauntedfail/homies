# Homies Brand Mark

## Overview

The Homies brand mark is a yellow smiling face with a raised fist to its lower right. It is stored as a self-contained 512x512 vector graphic (`viewBox="0 0 48 48"`) with embedded gradients and no external references.

## Single Source of Truth

- Source asset: [assets/brand/homies-logo.svg](../assets/brand/homies-logo.svg)

All raster and bundled desktop icons are derived from this SVG. Do not edit binary icon files under `apps/desktop/src-tauri/icons/` by hand.

## Regenerating Desktop Icons

Run the icon pipeline from any working directory:

```bash
bash scripts/build-icons.sh
```

Required local tools:

- `rsvg-convert` (`librsvg`) — renders every PNG onto an opaque white (`#FFFFFF`) plate via `--background-color=white` (do not render the SVG through ImageMagick directly). Each PNG is then re-encoded as 8-bit RGBA, because Tauri's `generate_context!` rejects bundle icons that are not RGBA.
- `magick` (ImageMagick 7) — builds the multi-resolution Windows `.ico` from the 1024x1024 rendered master
- `iconutil` (macOS) — packages the 10-image `AppIcon.iconset` into `icon.icns`

## Tauri Bundle Icons

`bundle.icon` in [apps/desktop/src-tauri/tauri.conf.json](../apps/desktop/src-tauri/tauri.conf.json) consumes these five files from `apps/desktop/src-tauri/icons/`:

- `icons/32x32.png` — 32x32 PNG
- `icons/128x128.png` — 128x128 PNG
- `icons/128x128@2x.png` — 256x256 HiDPI PNG
- `icons/icon.icns` — macOS icon bundle (16x16 through 512x512@2x)
- `icons/icon.ico` — Windows 32-bit multi-size icon (16, 32, 48, 64, 128, and 256 px)

[scripts/build-icons.sh](../scripts/build-icons.sh) also writes `apps/desktop/src-tauri/icons/icon.png` (1024x1024 PNG) alongside the five `bundle.icon` files.
