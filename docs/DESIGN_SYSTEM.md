# Homies Design System Specification

Canonical machine-readable design tokens and WCAG-verified pairings live in `DESIGN.md` at the repository root. This document defines the architectural rules for the desktop shell (`apps/desktop/src-tauri`) and frontend (`apps/desktop/ui`).

## 1. Visual Direction: Authentic macOS Telegram Parity

Homies is a privacy-first Telegram desktop client and dual-plane Hermes Agent console designed to feel indistinguishable from Swift/AppKit Telegram for macOS with a Telegram Blue accent identity and switchable light and dark themes.

- **Edge-to-edge split view:** The far-left folder rail (`72px`), conversation sidebar (`304px`), conversation timeline (`1fr`), and optional Hermes Agent console (`360px`–`420px`) meet flush along crisp `1px` hairlines (`--separator`). Panes are never rendered as floating rounded islands separated by outer gutters.
- **Unified chrome alignment:** Sidebar search header, chat header, and Hermes console header all lock to `52px` (`--chrome-height`). Telegram and Hermes composers dock cleanly in normal flex flow at the bottom edge with identical heights and `1px` top hairlines, preventing message overlap or clipping.
- **Floating Chat Windows (multi-window pop-out):** "Floating" refers to Telegram macOS's feature that opens a specific conversation in an independent native window (`chat-<id>` via Tauri v2 `WebviewWindowBuilder`) with optional Always-on-Top pinning, synchronized live with the shared `EngineRuntime`.
- **Native OS vibrancy & zero external assets:** Tauri applies native macOS `LiquidGlass`/`HudWindow` or Windows 11 `Mica` (never legacy Windows Acrylic/Blur). All fonts rely on OS system stacks (`SF Pro`, `Segoe UI Variable`, `SF Mono`, `Cascadia Mono`) with zero remote requests.

## 2. Switchable Light / Dark Surfaces & Telegram Blue Accent

All CSS custom properties are defined in `apps/desktop/ui/src/styles/tokens.css`:

- **Light Theme (default):**
  - `--bg-window`: `#f5f5f7`
  - `--bg-rail`: `#e9ebee`
  - `--bg-sidebar` / `--bg-chrome`: `#ffffff`
  - `--bg-canvas`: `#e6ebf0`
  - `--bg-console`: `#f7f8fa`
  - `--bg-elevated`: `#ffffff`
  - `--bg-bubble-in`: `#ffffff` (soft drop shadow, no stroke)
  - `--bg-bubble-out`: `#cbe3fd` (dark text)
- **Dark Theme (rail toggle, persisted as `homies-theme`):**
  - `--bg-window`: `#111214`
  - `--bg-rail`: `#141619`
  - `--bg-sidebar` / `--bg-chrome`: `#181a1f`
  - `--bg-canvas`: `#111317`
  - `--bg-console`: `#15171c`
  - `--bg-elevated`: `#20242b`
  - `--bg-bubble-in`: `#22262f`
  - `--bg-bubble-out`: `#2b5278`
- **Telegram Blue Accent (selection, outgoing bubbles, unread pills, links, primary CTAs):**
  - `--accent`: `#3390ec`
  - `--accent-hover`: `#53a6f5`
  - `--accent-solid` / `--accent-solid-hover`: `#2374cc` / `#1c6ec2` (filled controls and selected rows that carry white labels at WCAG AA)
  - `--accent-text`: `#6db3f2` on dark, `#1a66b5` on light
  - `--accent-wash`: `rgba(51, 144, 236, 0.14)`
  - `--accent-border`: `rgba(83, 166, 245, 0.38)`
- **Separated Semantic States:**
  - `--ok`: `#34d399` on dark, `#0f7a4a` on light (connected / completed — distinct from brand blue)
  - `--warn`: `#f59e0b` on dark, `#b45309` on light (approval / running / kill-switch / degraded)
  - `--danger`: `#f87171` on dark, `#dc2626` on light (errors / draft emphasis / destructive actions)
- **Theme-Aware Overlays:** `--fill-1` / `--fill-2` / `--fill-3` (tonal fills), `--inset` (code, quote, and media wells), `--scrim` (modal backdrop), `--bubble-in-shadow` / `--bubble-out-shadow`, and `--bubble-out-text` / `--bubble-out-meta` / `--bubble-out-link`. Poll shares use `--poll-fill` / `--poll-fill-chosen` over a solid 2px accent baseline. Scroll regions that can clip a row (`.console-scroll`, `.palette-list`) fade their trailing edge by `--scroll-fade` and carry the same bottom padding. Component styles never hard-code white or black alpha values. `--on-media-*` and the lightbox stage stay dark in both themes.
- **Secret Chat 4x4 Fingerprint Palette:**
  - `--fp-tone-0` (`#14202e`), `--fp-tone-1` (`#1c6ec2`), `--fp-tone-2` (`#3390ec`), `--fp-tone-3` (`#a9d1f9`).

## 3. Anti-Slop & Legibility Rules

- **Bespoke Brand Mark:** `apps/desktop/ui/src/components/HomiesMark.tsx` renders Homies' interlocking geometric mark (source for desktop icons in `apps/desktop/src-tauri/icons/`).
- **Zero Circular Status Dots:** Enforced statically via `.birkin/config.yaml` (`no-rounded-full-status-dots`). Connection, Dual-Plane health, E2EE, and agent states use typographic labels or crisp vertical/square accent bars.
- **11px Minimum Typography:** No microscopic 9px status widgets inside narrow rails. Dual-Plane health lives behind a compact rail status trigger that opens a clear popover.
- **Flat Section Hierarchy:** Avoid card-inside-card border nesting. Use `1px` hairline dividers, spacing, and subtle tonal fill steps instead of stroked boxes.
- **Uniform Circular Avatars:** All conversation avatars (including Secret Chats, marked with a subtle lock badge) use uniform circles (`50%`) with deterministic muted hues.
- **Spoiler Privacy:** Quoted reply previews automatically mask spoiler entity ranges so hidden spoilers never leak in plaintext.

## 4. Interaction, Accessibility & Compliance Surfaces

- **Keyboard-First Navigation:**
  - `Cmd/Ctrl+K` opens the Quick Switcher & Command Palette (chats, Secret Chats, topics, Hermes sisters, Floating Window pop-out, and privacy controls).
  - `Ctrl+F` opens the docked in-chat search bar (`900ms` debounce).
  - `/` opens the composer slash-command menu.
  - Visible `:focus-visible` outlines (`2px solid var(--accent-hover)`) and `@media (prefers-reduced-motion: reduce)` guards apply globally.
- **CJK / Japanese IME Safety:** Both Telegram and Hermes composers use `useImeGuard` (`compositionStart`, `compositionEnd`, `nativeEvent.isComposing`, `keyCode === 229`).
- **Telegram API ToS & Privacy Surfaces:**
  - Auth screen surfaces the Unofficial Client Disclosure (ToS 2.2) plus Pre-Auth Proxy and Network Kill-Switch.
  - Secret Chats retain `[E2EE SINGLE-DEVICE]` header indicator, TTL selector, 4x4 visual key fingerprint modal, vaulted media indicators, and two-step `Close & Shred` confirmation.
  - Channels render official `SponsoredMessage` cards unmodified (ToS 3.3).

## 5. Verification Gates

Every change must pass:
1. `npx -y -p @google/design.md designmd lint DESIGN.md` (token integrity & WCAG contrast),
2. `pnpm --dir apps/desktop/ui run verify:ui` (`tsc --noEmit`, Vitest suite, `vite build`),
3. `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, and
4. Rendered browser screenshot inspection across Telegram, Split, and Floating Chat Window views.
