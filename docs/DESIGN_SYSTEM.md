# Homies Design System Specification

Canonical machine-readable design tokens and WCAG-verified pairings live in `DESIGN.md` at the repository root. This document defines the architectural rules for the desktop shell (`apps/desktop/src-tauri`) and frontend (`apps/desktop/ui`).

## 1. Visual Direction: Component-Level Islands & Monochrome Depth

Homies is a native-feeling multi-gateway Hermes Conduit desktop shell designed around component-level floating islands, monochrome luminance hierarchy, and macOS Liquid Glass compositing:

- **Component-level island grid:** The icon rail (`60px`), conversation sidebar (`292px`), chat timeline stage (`1fr`), floating composer island, and optional inspector (`340px`) render as self-contained `16px`-rounded islands separated by uniform `8px` gutters with `1px` hairline perimeters, `inset 0 1px 0` top specular highlights, and ambient shadows.
- **macOS Overlay chrome & native Liquid Glass:** On macOS, `tauri.conf.json` configures `titleBarStyle: "Overlay"`, `hiddenTitle: true`, and `trafficLightPosition: { x: 16, y: 19 }` above a `36px` drag region. On macOS 26+, `macos_glass.rs` synchronizes an `NSGlassEffectContainerView` and one `NSGlassEffectView` per `[data-glass-island]` DOM rect beneath the transparent `WKWebView`, falling back to `HudWindow` vibrancy on older macOS and `apply_mica` on Windows 11.
- **Zero external assets:** Self-hosted `Inter Variable` and `IBM Plex Sans JP` plus OS system stacks render crisp typography with zero remote requests.

## 2. Monochrome Three-Theme System (`Dark` / `Light` / `Black OLED`)

All CSS custom properties live in `apps/desktop/ui/src/styles/tokens.css`, persisted under `homies-theme` (`dark` | `light` | `black`) and `homies-render-mode` (`native` | `standard`):

- **Minimal primary accent (`--accent`):** Cool slate-blue (`#3B82F6` dark/black, `#2563EB` light) is reserved strictly for `:focus-visible`, links, `@mention` text, and active stream badges. Primary CTAs, selected rows, active rail tabs, and outgoing bubbles rely on monochrome luminance contrast and 3D layer elevation.
- **Dark (Graphite, default):** `#0A0B0D` window bed with `#131418`–`#1E2027` layered surfaces.
- **Light (Paper):** `#EAECF0` window bed with `#F5F6F8`–`#FFFFFF` crisp paper surfaces and `#141518` primary CTAs.
- **Black (OLED):** True `#000000` canvas and window bed with `#08080A`–`#121215` elevated islands and specular rim separation.
- **Native Mode (`data-render-mode="native"`):** Translucent web island veils (`--bg-rail`, `--bg-sidebar`, `--bg-stage`, `--bg-composer-island`, `--bg-console`) let per-island hardware `NSGlassEffectView` refraction and edge specular shine through while preserving WCAG contrast.

## 3. Icon-Only Rail & Anti-Slop Rules

- **Muse / ChatGPT icon-only tabs:** Scope tabs (`All`, `Chats`, `Groups`, `Needs`) omit visible text labels in favor of enlarged `21px` monochrome icons inside `42px x 42px` squircles with accessible `aria-label`s, delayed hover tooltips, and numeric pending-item pills.
- **Zero circular status dots:** Enforced statically via `.birkin/config.yaml` (`no-rounded-full-status-dots`). Gateway health uses crisp `14px x 2px` geometric bars and typographic tags.
- **Single-line calm rows:** Conversation rows present clean circular monochrome-slate avatars, concise inline gateway metadata, and monochrome unread pills without stacked colored badge clutter.

## 4. Interaction & UX Iron Laws

- **Drag-safe click-outside dismissal:** `useModalDismiss` closes the Command Palette and all modals when clicking the backdrop (like `Escape`), while ignoring drags that originate inside the dialog.
- **Keyboard parity:** `Cmd/Ctrl+K` toggles the Command Palette (with hover/arrow synchronization, IME guard, and theme/glass actions), `Cmd/Ctrl+F` opens in-chat search, `Cmd/Ctrl+I` toggles the inspector, `Cmd/Ctrl+N` opens New Chat, and `Cmd/Ctrl+Shift+N` opens New Group.
- **Composer polish:** The floating `.composer-island` auto-expands up to `160px`, preserves `useImeGuard` CJK composition safety, and dismisses `@mention` / `/` popovers on `Escape` or outside click.

## 5. Verification Gates

Every change must pass:
1. `npx -y -p @google/design.md designmd lint DESIGN.md` (token integrity & WCAG contrast),
2. `pnpm --dir apps/desktop/ui run verify:ui` (`tsc --noEmit`, Vitest suite, `vite build`),
3. `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`,
4. `birkin check`, and
5. Rendered browser visual inspection across Light, Dark, Black (OLED), Command Palette, and Floating Window views.
