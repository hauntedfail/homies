---
version: beta
name: Homies Native Desktop
description: Component-level floating island desktop shell with monochrome luminance depth, Light/Dark/OLED Black themes, icon-only rail navigation, and macOS Liquid Glass native mode.
colors:
  primary: "#3B82F6"
  primary-solid: "#E5E7EC"
  primary-solid-hover: "#F1F2F5"
  primary-text: "#7AAEF8"
  primary-surface: "#2A2D36"
  bg-window: "#0A0B0D"
  bg-rail: "#131418"
  bg-sidebar: "#14151A"
  bg-canvas: "#121317"
  bg-chrome: "#17181D"
  bg-elevated: "#1E2027"
  bg-bubble-in: "#1C1E24"
  text-primary: "#F2F3F5"
  text-secondary: "#9FA6B2"
  text-muted: "#8B92A0"
  text-on-accent: "#0B0C0E"
  semantic-ok: "#34D399"
  semantic-warn: "#FBBF24"
  semantic-danger: "#FECACA"
typography:
  pane-title:
    fontFamily: "Inter Variable, IBM Plex Sans JP, -apple-system, BlinkMacSystemFont, SF Pro Display, Segoe UI Variable Display, system-ui, sans-serif"
    fontSize: 14.5px
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  body:
    fontFamily: "Inter Variable, IBM Plex Sans JP, -apple-system, BlinkMacSystemFont, SF Pro Text, Segoe UI Variable, system-ui, sans-serif"
    fontSize: 13.5px
    fontWeight: 400
    lineHeight: 1.48
  meta:
    fontFamily: "Inter Variable, IBM Plex Sans JP, -apple-system, BlinkMacSystemFont, SF Pro Text, Segoe UI Variable, system-ui, sans-serif"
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
  island: 16px
  bubble: 18px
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
    width: 74px
  chat-sidebar:
    backgroundColor: "{colors.bg-sidebar}"
    textColor: "{colors.text-primary}"
    width: 292px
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

Homies is a native macOS-first multi-gateway Hermes Conduit desktop shell built around component-level floating islands, monochrome luminance hierarchy, and per-island macOS Liquid Glass rendering.

## Monochrome Depth & Three Themes

- **Achromatic Luminance & Zero Pure White:** Zero pure white (`#FFFFFF`) fills appear anywhere across Dark, Light, or OLED Black themes. Cool slate-blue (`#3B82F6` / `#2563EB`) is reserved strictly for keyboard focus outlines, hyperlinks, and `@mention` references. Selected chat rows, active rail tabs, and active composer selections keep `background: transparent` across all modes and distinguish selection via concentric `10px` geometry, hairline specular borders, left indicator bars, and Layer-2 native glass elevation.
- **Dark (Graphite, default):** Neutral obsidian/graphite steps (`#0A0B0D` window bed, `#131418` rail, `#14151A` sidebar/inspector, `#17181D` timeline stage) with crisp `1px` specular top highlights (`inset 0 1px 0`) and soft ambient shadows.
- **Light (Paper):** Tonal alabaster surfaces (`#E1E3E8` window bed, `#E7E9EE` rail, `#ECEEF2` sidebar, `#F2F3F6` stage, `#F7F8FA` text surfaces) with dark `#141518` primary CTAs in Standard mode.
- **Black (OLED):** True `#000000` canvas and window bed with `#08080A`–`#09090B` islands separated by subtle specular edges.

## Stacked Apple Liquid Glass & Per-Gateway Composer

- **Stacked Uncolored Apple Liquid Glass (`macos_glass.rs`):** Native mode mounts `window_vibrancy::apply_liquid_glass` at Layer 0 as the full-window glass bed, stacks three `NSGlassEffectContainerView` strata (`homies-glass-layer-1` shell islands, `homies-glass-layer-2` message bubbles/active rows/composer, `homies-glass-layer-3` modals/popovers/command palette), keeps every `NSGlassEffectView` strictly uncolored (`setTintColor(None)`), disables all CSS `backdrop-filter`, and sets every CSS web surface/fill/CTA/avatar variable to `transparent`.
- **Zero-Header Spatial Island Grid & Responsive Breakpoints:** The `74px` left column places a `36px` floating `.window-controls-island` capsule directly above the icon rail (`titleBarStyle: "Overlay"`, traffic lights centered at `19, 26`), aligned flush at the top edge alongside the sidebar (`292px`), timeline stage (`1fr`), and optional inspector (`340px`) with `8px` gutters and draggable panel headers (`-webkit-app-region: drag`). Narrow viewports collapse gracefully (`<= 920px` single inspector drawer, `<= 680px` compact `58px` rail, `<= 520px` concise composer trigger).
- **Per-Gateway Model & Reasoning Popover (`ComposerControls`):** Direct chats (`conversation.kind === "direct"`) show one compact `26px` capsule trigger opening a single Layer-3 popover (`min(320px, calc(100vw - 24px))`) populated dynamically from the owning gateway's Hermes `model.options` provider catalog + profiles, alongside a conditional 5-level `Reasoning effort` scale (`Off`/`Low`/`Med`/`High`/`Max`), syncing live via `config.set` (`CoreCommand::SetSessionConfig`) and `session.info` events. Multi-gateway groups hide the 1:1 selector cleanly.
- **Rich Markdown & iMessage Bubbles:** Renders fenced code blocks with Copy, tables, lists, links, and `@mentions` in `14.5px` / `1.68` body text with `"palt"` kerning on headings. Consecutive same-sender messages within 120s group into bursts with continuous outer corners, curved Bézier tails on `single`/`last` bubbles, and spring arrival animation.

## Icon-Only Rail & UX Laws

- **Icon-Only Navigation Tabs:** Modeled on Muse and ChatGPT desktop, the 4 scope tabs (`All`, `Chats`, `Groups`, `Needs`) omit visible text labels and enlarge crisp monochrome icons to `21px` inside `42px x 42px` squircles with delayed hover tooltips and numeric badges for pending approvals.
- **Click-Outside Dismissal & Keyboard Parity:** Clicking outside the Command Palette (`Cmd/Ctrl+K` toggle), modals, or composer `@mention` / `/` popovers dismisses them cleanly (drag-safe backdrop detection so selecting text never closes a dialog).
