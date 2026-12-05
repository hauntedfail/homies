# Homies Design System Specification

## 1. Visual Direction & Native OS Material Philosophy

Homies is a lightweight, privacy-first Telegram desktop client and dual-plane Hermes Agent console styled after Swift-native macOS Telegram rather than generic web-wrapper chat apps.

- **True OS translucency:** Root HTML/body backgrounds stay transparent so native OS materials show through cleanly:
  - **macOS 26+:** `NSGlassEffectView` (`LiquidGlass`) with fallback to `NSVisualEffectView` on older macOS releases.
  - **Windows 11:** `Mica` backdrop exclusively (explicitly avoiding Windows 11 `Acrylic`/`Blur` due to `22621+` drag/resize performance regressions).
- **Floating chrome geometry:** Sidebar, chat list, conversation timeline, composer, and Hermes Agent console sit as distinct translucent panels separated by crisp `1px` translucent hairline borders (`--border-subtle`, `--border-medium`, `--border-strong`) with restrained radii (`8px`–`20px`) and airy padding.
- **100% bundled local assets:** Zero remote fonts, zero CDNs, zero third-party script or iframe origins. Typography relies on native OS system font stacks (`SF Pro`, `Segoe UI Variable`, `SF Mono`, `Cascadia Mono`).

## 2. Bespoke Blue-Green Color & Surface Tokens

All color and material tokens are defined in `apps/desktop/ui/src/styles/tokens.css`:

- **Primary Blue-Green Accents:**
  - `--accent`: `#0d9488`
  - `--accent-bright`: `#14b8a6`
  - `--accent-soft`: `#2dd4bf`
  - `--accent-deep`: `#0f766e`
  - `--accent-wash`: `rgba(20, 184, 166, 0.14)`
  - `--accent-border`: `rgba(45, 212, 191, 0.34)`
- **Slate-Glass Surfaces:**
  - `--surface-rail`: `rgba(12, 24, 30, 0.68)`
  - `--surface-panel`: `rgba(15, 30, 38, 0.58)`
  - `--surface-elevated`: `rgba(21, 41, 51, 0.74)`
  - `--surface-card`: `rgba(24, 47, 58, 0.62)`
  - `--surface-input`: `rgba(9, 19, 24, 0.66)`
  - `--surface-bubble-in`: `rgba(25, 48, 59, 0.72)`
  - `--surface-bubble-out`: blue-green tinted translucent gradient
  - `--surface-modal`: `rgba(13, 27, 34, 0.92)`
- **Semantic States:**
  - `--ok`: `#2dd4bf`
  - `--warn`: `#f59e0b`
  - `--danger`: `#f87171`
- **Secret Chat 4x4 Fingerprint Grid Palette:**
  - `--fp-tone-0` (`#0b2229`), `--fp-tone-1` (`#0d9488`), `--fp-tone-2` (`#2dd4bf`), `--fp-tone-3` (`#99f6e4`).

## 3. Brand Mark & Anti-Slop Rules

- **Bespoke SVG Mark:** `apps/desktop/ui/src/components/HomiesMark.tsx` renders Homies' custom geometric interlocking frame in blue-green gradients (also used as the source for desktop application icons in `apps/desktop/src-tauri/icons/`).
- **Zero Circular Status Dots:** Enforced statically via `.birkin/config.yaml` (`no-rounded-full-status-dots`). Connection, Dual-Plane health, Secret Chat E2EE state, and agent status MUST use crisp typographic labels (`READY`, `E2EE`, `LIVE`, `DEGRADED`, `OFFLINE`), hairline vertical accent bars, or sharp geometric badges.
- **No Unnecessary Chrome:** Voice/video call buttons, standalone contacts tabs, stories strips, and gifts panels are intentionally omitted.

## 4. Interaction, Accessibility & Compliance Surfaces

- **Keyboard-First Navigation:**
  - `Cmd/Ctrl+K` opens the Quick Switcher & Command Palette (chats, Secret Chats, topics, Hermes sisters, and privacy actions).
  - `Ctrl+F` opens the in-chat search overlay with a `900ms` debounce before querying TDLib.
  - `/` opens the slash-command popover inside the composer.
  - Every interactive element carries visible `:focus-visible` outlines (`2px solid var(--accent-soft)`).
- **Japanese / CJK IME Composition Safety:**
  - Both Telegram and Hermes composers enforce `useImeGuard` (`compositionStart`, `compositionEnd`, `nativeEvent.isComposing`, `keyCode === 229`) so pressing Enter to confirm IME candidates never prematurely sends a message.
- **Privacy & Telegram API ToS Surfaces:**
  - Auth screen prominently displays the Unofficial Client Disclosure (ToS 2.2) and exposes Pre-Auth Proxy (SOCKS5/HTTP/MTProxy) and Network Kill-Switch controls prior to login.
  - Secret Chats show `[E2EE SINGLE-DEVICE]` header controls, self-destruct TTL selector, 4x4 visual key fingerprint modal, encrypted vaulted media indicators, and destructive `Close & Shred` confirmation.
  - Channels render official `SponsoredMessage` cards unmodified (ToS 3.3) with explicit `Sponsored` attribution.
- **Dual-Plane Agent Console:**
  - Plane A (Telegram) and Plane B (Hermes `hermes-gateway-v1`) surface independent health strips and error banners so failure in one plane never obscures or disrupts the other.
  - Streaming reasoning (`<tg-thinking>` / `thinking.delta`) renders in collapsible accordions alongside chronological tool calls and interactive `srq-<n>` approval/clarify/sudo/secret cards.

## 5. UI Verification Gate

Every UI change must pass `pnpm --dir apps/desktop/ui run verify:ui`, which executes:
1. Strict TypeScript check (`tsc --noEmit`),
2. Full Vitest + React Testing Library + jsdom behavioral suite (`vitest run` covering IME safety, Secret Chat fingerprint/TTL/shredding, Channel Sponsored Messages, Dual-Plane Hermes approvals, `Cmd/Ctrl+K`, and 900ms debounced `Ctrl+F`), and
3. Production Vite bundle compilation (`vite build`) verified free of remote URLs.
