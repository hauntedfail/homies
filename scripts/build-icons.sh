#!/usr/bin/env bash
# Regenerate all Homies Tauri desktop icons from assets/brand/homies-logo.svg.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
SOURCE_SVG="$REPO_ROOT/assets/brand/homies-logo.svg"
ICONS_DIR="$REPO_ROOT/apps/desktop/src-tauri/icons"

usage() {
  cat <<'EOF'
Usage:
  scripts/build-icons.sh [--help]

Regenerates all Homies desktop icon artifacts under apps/desktop/src-tauri/icons/
from assets/brand/homies-logo.svg using rsvg-convert, magick, and iconutil.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

for tool in rsvg-convert magick iconutil; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERROR: Missing required tool: $tool" >&2
    exit 1
  fi
done

if [[ ! -f "$SOURCE_SVG" ]]; then
  echo "ERROR: Brand SVG source not found: $SOURCE_SVG" >&2
  exit 1
fi

TMP_DIR=""
cleanup() {
  if [[ -n "$TMP_DIR" && -d "$TMP_DIR" ]]; then
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT

TMP_DIR="$(mktemp -d)"
MASTER_PNG="$TMP_DIR/master.png"
ICONSET_DIR="$TMP_DIR/AppIcon.iconset"

mkdir -p "$ICONS_DIR" "$ICONSET_DIR"

# Tauri's generate_context! rejects bundle icons that are not RGBA, and the mark
# ships on an opaque white plate, so every PNG is rendered on white and then
# re-encoded as 8-bit RGBA.
render_png() {
  local size="$1"
  local dest="$2"
  local tmp_png="$TMP_DIR/render-${size}.png"
  rsvg-convert -w "$size" -h "$size" --background-color=white -o "$tmp_png" "$SOURCE_SVG"
  magick "$tmp_png" -alpha on -depth 8 PNG32:"$dest"
}

render_png 1024 "$MASTER_PNG"

render_png 32 "$ICONS_DIR/32x32.png"
echo "Wrote apps/desktop/src-tauri/icons/32x32.png"

render_png 128 "$ICONS_DIR/128x128.png"
echo "Wrote apps/desktop/src-tauri/icons/128x128.png"

render_png 256 "$ICONS_DIR/128x128@2x.png"
echo "Wrote apps/desktop/src-tauri/icons/128x128@2x.png"

cp -f "$MASTER_PNG" "$ICONS_DIR/icon.png"
echo "Wrote apps/desktop/src-tauri/icons/icon.png"

render_png 16 "$ICONSET_DIR/icon_16x16.png"
cp -f "$ICONS_DIR/32x32.png" "$ICONSET_DIR/icon_16x16@2x.png"
cp -f "$ICONS_DIR/32x32.png" "$ICONSET_DIR/icon_32x32.png"
render_png 64 "$ICONSET_DIR/icon_32x32@2x.png"
cp -f "$ICONS_DIR/128x128.png" "$ICONSET_DIR/icon_128x128.png"
cp -f "$ICONS_DIR/128x128@2x.png" "$ICONSET_DIR/icon_128x128@2x.png"
cp -f "$ICONS_DIR/128x128@2x.png" "$ICONSET_DIR/icon_256x256.png"
render_png 512 "$ICONSET_DIR/icon_256x256@2x.png"
cp -f "$ICONSET_DIR/icon_256x256@2x.png" "$ICONSET_DIR/icon_512x512.png"
cp -f "$MASTER_PNG" "$ICONSET_DIR/icon_512x512@2x.png"

iconutil -c icns "$ICONSET_DIR" -o "$ICONS_DIR/icon.icns"
echo "Wrote apps/desktop/src-tauri/icons/icon.icns"

magick "$MASTER_PNG" -define icon:auto-resize=256,128,64,48,32,16 "$ICONS_DIR/icon.ico"
echo "Wrote apps/desktop/src-tauri/icons/icon.ico"
