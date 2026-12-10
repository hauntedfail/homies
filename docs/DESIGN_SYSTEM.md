# Homies Design System Specification

Canonical machine-readable design tokens and WCAG-verified pairings live in `DESIGN.md` at the repository root. This document defines the architectural rules for the desktop shell (`apps/desktop/src-tauri`) and frontend (`apps/desktop/ui`).

## 1. Visual Direction: Component-Level Islands & Monochrome Depth

Homies is a native-feeling multi-gateway Hermes Conduit desktop shell designed around component-level floating islands, monochrome luminance hierarchy, and macOS Liquid Glass compositing:

- **Component-level island grid & responsive layout:** The `74px` left column pairs an independent `36px` floating `.window-controls-island` capsule above the icon rail with `8px` gutter, aligned flush at the top edge alongside the conversation sidebar (`292px`), chat timeline stage (`1fr`), floating composer island, and optional inspector (`340px`). Every island uses `16px` corners, `1px` hairline borders, `inset 0 1px 0` top specular highlights, and ambient shadows with zero empty top header space. Responsive media queries adapt cleanly at `<= 920px`, `<= 680px`, and `<= 520px`.
- **Stacked Uncolored Apple Liquid Glass:** `tauri.conf.json` configures `titleBarStyle: "Overlay"`, `hiddenTitle: true`, and `trafficLightPosition: { x: 19, y: 26 }` centered inside `.window-controls-island`, while panel headers serve as draggable regions (`-webkit-app-region: drag`). On macOS 26+, `vibrancy.rs` + `macos_glass.rs` apply `window_vibrancy::apply_liquid_glass` at Layer 0 and stack three `NSGlassEffectContainerView` strata (`homies-glass-layer-1` shell islands, `homies-glass-layer-2` bubbles/active rows/composer, `homies-glass-layer-3` overlays/popovers), strictly calling `setTintColor(None)` on every `NSGlassEffectView` while synchronizing macOS 27 `NSGlassTintAmount` and `accessibilityDisplayShouldReduceTransparency`. Older macOS falls back to `HudWindow` vibrancy and Windows 11 uses `apply_mica`.
- **Zero external assets:** Self-hosted `Inter Variable` and `IBM Plex Sans JP` plus OS system stacks render crisp typography (`14.5px`, `1.68` line-height in message bubbles; `"palt"` on headings) with zero remote requests.

## 2. Achromatic Three-Theme System (`Dark` / `Light` / `Black OLED`)

All CSS custom properties live in `apps/desktop/ui/src/styles/tokens.css`, persisted under `homies-theme` (`dark` | `light` | `black`) and `homies-render-mode` (`native` | `standard`):

- **Zero pure white `#ffffff` fills & zero selection background colors:** Every surface, CTA, and bubble uses neutral stepped luminance in Standard mode, and every selected row/tab/control (`.chat-row.active`, `.rail-tab-btn.active`, `.rail-gw-btn.active`, `.rail-icon-btn.active`, `.composer-popover-item.selected`, `.effort-step.active`) uses `background: transparent` with hairline borders, indicator bars, and optical depth rather than color blocks.
- **Minimal primary accent (`--accent`):** Cool slate-blue (`#3B82F6` dark/black, `#2563EB` light) is reserved strictly for `:focus-visible`, links, and `@mention` text.
- **Native Mode (`data-render-mode="native"`):** Forces every web surface/fill/CTA/avatar CSS variable to `transparent` and disables CSS `backdrop-filter` globally so stacked hardware `NSGlassEffectView` layers render uninterrupted over the Layer-0 window glass bed.

## 3. Icon-Only Rail, Rich Messages & Per-Gateway Composer Controls

- **Muse / ChatGPT icon-only tabs:** Scope tabs (`All`, `Chats`, `Groups`, `Needs`) omit visible text labels in favor of enlarged `21px` monochrome icons inside `42px x 42px` squircles with accessible `aria-label`s, delayed hover tooltips, and numeric pending-item pills.
- **Rich Markdown & iMessage bursts:** `RichMarkdown` safely renders fenced code with Copy, tables, blockquotes, lists, inline code, links, and `@mentions`. Consecutive same-sender messages within 120 seconds merge into bursts with continuous outer corners, curved Bézier tails only on `single`/`last` bubbles, and spring arrival animation (`prefers-reduced-motion` guarded).
- **Per-Gateway Model & Reasoning Popover (`ComposerControls`):** On 1:1 Direct Chats (`conversation.kind === "direct"`), one compact `26px` trigger opens a single Layer-3 popover (`min(320px, calc(100vw - 24px))`) backed dynamically by the owning gateway's Hermes `model.options` provider catalog + profiles and a 5-step `Reasoning effort` scale (`Off`, `Low`, `Med`, `High`, `Max`), switching live over `config.set` (`CoreCommand::SetSessionConfig`) and `session.info`. Multi-gateway groups hide this 1:1 bar cleanly.
- **Zero circular status dots:** Enforced statically via `.birkin/config.yaml` (`no-rounded-full-status-dots`). Streaming uses geometric 3-bar pulse meters (`.typing-pulse-bars`), and gateway health uses `14px x 2px` bars.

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
