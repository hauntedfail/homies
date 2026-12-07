---
version: alpha
name: Homies Native Desktop
description: Edge-to-edge macOS-native Telegram client and dual-plane Hermes agent console with Telegram Blue accents and switchable light and dark themes.
colors:
  primary: "#3390EC"
  primary-solid: "#2374CC"
  primary-solid-hover: "#1C6EC2"
  primary-text: "#1A66B5"
  primary-surface: "#CBE3FD"
  bg-window: "#F5F5F7"
  bg-rail: "#E9EBEE"
  bg-sidebar: "#FFFFFF"
  bg-canvas: "#E6EBF0"
  bg-chrome: "#FFFFFF"
  bg-elevated: "#FFFFFF"
  bg-bubble-in: "#FFFFFF"
  text-primary: "#17191C"
  text-secondary: "#525D6B"
  text-muted: "#606A79"
  text-on-accent: "#FFFFFF"
  semantic-ok: "#0F7A4A"
  semantic-warn: "#B45309"
  semantic-danger: "#DC2626"
typography:
  pane-title:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Display, Segoe UI Variable Display, system-ui, sans-serif"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Segoe UI Variable, system-ui, sans-serif"
    fontSize: 13.5px
    fontWeight: 400
    lineHeight: 1.45
  meta:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Segoe UI Variable, system-ui, sans-serif"
    fontSize: 11.5px
    fontWeight: 500
    lineHeight: 1.35
  mono:
    fontFamily: "ui-monospace, SF Mono, Cascadia Mono, Consolas, monospace"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 1.5
rounded:
  xs: 6px
  sm: 8px
  md: 10px
  lg: 14px
  bubble: 16px
  pill: 999px
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  chrome-height: 52px
components:
  window-shell:
    backgroundColor: "{colors.bg-window}"
    textColor: "{colors.text-primary}"
    typography: "{typography.body}"
  folder-rail:
    backgroundColor: "{colors.bg-rail}"
    textColor: "{colors.text-secondary}"
    width: 72px
  chat-sidebar:
    backgroundColor: "{colors.bg-sidebar}"
    textColor: "{colors.text-primary}"
    width: 304px
  chat-canvas:
    backgroundColor: "{colors.bg-canvas}"
    textColor: "{colors.text-primary}"
  chrome-bar:
    backgroundColor: "{colors.bg-chrome}"
    textColor: "{colors.text-primary}"
    height: 52px
  bubble-incoming:
    backgroundColor: "{colors.bg-bubble-in}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.bubble}"
    padding: 10px
  bubble-outgoing:
    backgroundColor: "{colors.primary-surface}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.bubble}"
    padding: 10px
  button-primary:
    backgroundColor: "{colors.primary-solid}"
    textColor: "{colors.text-on-accent}"
    rounded: "{rounded.sm}"
    padding: 8px
  button-primary-hover:
    backgroundColor: "{colors.primary-solid-hover}"
    textColor: "{colors.text-on-accent}"
    rounded: "{rounded.sm}"
    padding: 8px
  button-secondary:
    backgroundColor: "{colors.bg-elevated}"
    textColor: "{colors.text-primary}"
    rounded: "{rounded.sm}"
    padding: 8px
  meta-label:
    backgroundColor: "{colors.bg-sidebar}"
    textColor: "{colors.text-muted}"
    typography: "{typography.meta}"
  link-accent:
    backgroundColor: "{colors.bg-bubble-in}"
    textColor: "{colors.primary-text}"
    typography: "{typography.body}"
  status-ok:
    backgroundColor: "{colors.bg-chrome}"
    textColor: "{colors.semantic-ok}"
    typography: "{typography.meta}"
  status-warn:
    backgroundColor: "{colors.bg-chrome}"
    textColor: "{colors.semantic-warn}"
    typography: "{typography.meta}"
  status-danger:
    backgroundColor: "{colors.bg-chrome}"
    textColor: "{colors.semantic-danger}"
    typography: "{typography.meta}"
---

## Overview

Homies is a native-feeling desktop Telegram client and dual-plane Hermes Agent console modeled directly on Swift/AppKit Telegram for macOS. Every pane meets edge to edge along crisp 1px hairline separators rather than floating inside rounded card gutters, so the application reads as an authentic OS client rather than a web dashboard.

## Colors

- **Light Theme First:** Light is the default and the reference theme (`#F5F5F7` window, white sidebar and chrome, `#E6EBF0` canvas, white incoming bubbles with a soft shadow, pale blue `#CBE3FD` outgoing bubbles with dark text). The front matter above lists the light values. Dark keeps the neutral graphite hierarchy (`#111214` to `#20242B`) with a deep blue `#2B5278` outgoing bubble. The rail theme toggle persists the choice in `localStorage` under `homies-theme`, and both themes share the same geometry and hairline system.
- **Telegram Blue Accent (`#3390EC` / `#2374CC` / `#1A66B5`):** Reserve Telegram Blue exclusively for active navigation indicators, outgoing message bubbles, unread counters, links/mentions, and primary committing actions. White labels never sit on `#3390EC` (3.3:1); filled controls and the selected row use the solid step `#2374CC` (4.7:1), and blue text on light surfaces uses `#1A66B5`.
- **Theme-Aware Overlays:** Never hard-code white or black alpha fills in component styles. Use `--fill-1` to `--fill-3`, `--inset`, `--scrim`, and the `--bubble-*` tokens so every surface resolves in both themes. Chips drawn over media and the lightbox stage pin the dark set (`--on-media-*`).
- **Distinct Semantic States:** Use green (`#0F7A4A` light, `#34D399` dark) for healthy/completed states, amber (`#B45309` light, `#F59E0B` dark) for pending approvals and kill-switch warnings, and red (`#DC2626` light, `#F87171` dark) for errors, drafts, and destructive actions so semantic status never collides with the brand accent.

## Typography

- Rely exclusively on bundled OS system font stacks (`SF Pro`, `Segoe UI Variable`, `SF Mono`, `Cascadia Mono`) with zero remote font requests.
- Enforce an 11px legibility floor across the entire app; never ship 9px micro-telemetry inside narrow rails.
- Use `tabular-nums` for all timestamps, unread counters, and durations.

## Layout

- **Edge-to-Edge Split View:** Far-left folder rail (`72px`) | conversation sidebar (`304px`) | conversation timeline (`1fr`) | optional Hermes agent console (`360px`–`420px` in split mode). Separated solely by 1px hairline dividers (`--separator`).
- **Unified 52px Header Rhythm:** Sidebar search bar, conversation header, and Hermes console header share an exact `52px` height and bottom hairline so the horizontal horizon stays continuous across all columns.
- **Docked Chronology & Composer:** Headers and composers participate in normal flex layout (`flex-shrink: 0`) rather than `position: absolute` overlays so messages never clip or scroll beneath the composer.
- **Floating Chat Windows:** "Floating" refers to Telegram macOS's detached multi-window chat pop-out (`chat-<id>` Tauri window with optional Always-on-Top pin), never floating island cards inside the main viewport.

## Elevation & Depth

- Structural panes use tonal surface stepping (light: `#E9EBEE` rail, white sidebar/chrome, `#E6EBF0` timeline canvas; dark: `#141619` rail, `#181A1F` sidebar/chrome, `#111317` timeline canvas) and 1px hairlines instead of heavy drop shadows.
- Reserve backdrop blur and drop shadows strictly for transient overlays: command palette, modals, lightboxes, slash-command menus, and hover message action bars.

## Shapes

- Panes have `0px` outer corner radius; inner interactive rows use `10px`, controls use `8px`, message bubbles use `16px` with subtle directional tails, and avatars are uniform circles (`50%`) including Secret Chats (distinguished by a crisp lock badge).
- Never use circular status dots (`rounded-full` tiny dots). Represent connection and run states with typographic labels or crisp 2px–3px geometric bars.

## Components

- **Folder Rail:** Telegram macOS vertical icon + 11px label rhythm with explicit dividers separating Accounts, Folders, Plane Mode, and Utility/Health actions.
- **Chat Row:** 42px circular avatar with deterministic muted hue, single-line title with inline `[E2EE]` marker where required, right-aligned timestamp, second-line preview with highlighted draft prefix, unread pill, and hover pop-out button.
- **Message Bubble:** Clean incoming/outgoing contrast, spoiler-masked reply quotes, Telegram-style double-check delivery mark on outgoing messages, and hover-revealed compact action strip.
- **Hermes Console:** Identical 52px header and docked composer baseline as Telegram; flat 1px section dividers instead of nested stroked cards; approval prompts and live output prioritized above collapsible reasoning/tools/subagents.

## Do's and Don'ts

- **Do** align headers and composers across split panes to the exact same pixel height.
- **Do** keep static status tags borderless and visually distinct from interactive buttons.
- **Don't** wrap main columns in rounded floating cards with viewport gutters.
- **Don't** overlap the message list with `position: absolute` headers or composers.
- **Don't** leak blurred spoiler text inside quoted reply previews.
