# Changelog

All notable changes to Homies are documented in this file.

## [0.2.1] - 2026-12-11

### Added
- **Floating pane chrome:** Pane headers now float over their scrolling views on a masked blur scrim (`useChromeHeight` reserves `--pane-chrome-height` / `--timeline-chrome-height`) instead of owning an opaque strip, and the chat rhythm was retuned to a single 4pt/8pt scale.
- **Detached call window:** The call window is a projection of the main window's call state machine and syncs accept/decline/cancel/mute/speaker/end back to it.
- **Standard-mode glass fallback:** Web/Windows/Linux standard rendering now paints a neutral translucent material (fills, hairlines, `backdrop-filter`) with no hue and no per-theme glass tint.
- **Brand source and icon pipeline:** Tracked the Homies logo as `assets/brand/homies-logo.svg`, derived every desktop icon from it through `scripts/build-icons.sh`, and documented the mark in `docs/brand.md`.

### Changed
- **Brand mark redrawn in Apple's emoji language, iced out:** Hue-shifting rim, crescent gloss cap, brown eyes and a teeth-band mouth with no outlines, wearing an eleven-link pave chain and staggered silver signet rings with recessed crosses.
- **Conduit HTTP client split into domain modules (`homies-hermes`):** `conduit_api` is now a directory of focused modules instead of one god file, with shared wire types in `conduit_types.rs`.

### Fixed
- **Idempotent wait answers and truthful turn state:** Duplicate clicks, resends and snapshot replays of `/waiting` answers all converge, `message.complete` seals the turn regardless of status, and late deltas no longer revive the working indicator.
- **Legible headers at narrow widths:** Header controls keep their hit areas and labels instead of collapsing when the timeline narrows.

## [0.2.0] - 2026-12-10

### Added
- **Unified multi-gateway Hermes Conduit shell (`homies-hermes`, `homies-core`):** Replaced TDLib backend with direct `hermes-gateway-v1` WebSocket JSON-RPC 2.0 and Conduit plugin transport, cross-gateway room orchestration (`host_rpc` and `member_copy` deduplication), local Hermes and Conduit discovery auto-import, and legacy/canonical RPC parity.
- **Stacked uncolored Apple Liquid Glass (`macos_glass.rs`, `vibrancy.rs`):** Mounted `NSGlassEffectContainerView` strata (Layers 0–3) over the window Liquid Glass bed with strict `setTintColor(None)`, zero CSS `backdrop-filter` in native mode, and live macOS 27 `NSGlassTintAmount` and `accessibilityDisplayShouldReduceTransparency` synchronization.
- **Per-gateway ComposerControls (`ComposerControls.tsx`):** Replaced hardcoded/HTML select prompt bars with a compact mobile-aware popover backed by real Hermes `model.options` provider catalogs and `config.set` (`model` / `reasoning`) synchronization on 1:1 Direct Chats.
- **Zero-header island architecture & monochrome themes:** Added independent `.window-controls-island` overlay placement, icon-only rail navigation, Dark / Light / OLED Black themes with zero pure white fills, and transparent active-selection styling across tabs, chat rows, and composer controls.
- **Rich Markdown & iMessage bursts:** Rendered fenced code blocks with Copy, tables, lists, links, `@mentions`, consecutive burst corner continuity, curved Bézier tails, and spring arrival physics (`prefers-reduced-motion` guarded).
- **Mechanical invariants & audits:** Added `.birkin/config.yaml` static checks, `shell_invariants.rs` tests, and `liquid_glass_invariants.test.tsx`.

### Fixed
- **macOS custom-protocol bundling:** Enabled `tauri/custom-protocol` by default and stripped TDLib dependencies from macOS (`arm64`, `x64`) and Windows (`x64`) release bundles.
