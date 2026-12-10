---
version: beta
name: Homies Native Desktop
description: Component-level floating island desktop shell with monochrome luminance depth, Light/Dark/OLED Black themes, icon-only rail navigation, and macOS Liquid Glass native mode.
colors:
  primary: "#3B82F6"
  primary-solid: "#F3F4F6"
  primary-solid-hover: "#FFFFFF"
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
    width: 60px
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

- **Minimal Primary Accent:** Reserve cool slate-blue (`#3B82F6` / `#2563EB`) strictly for keyboard focus outlines, hyperlinks, `@mention` references, and active stream badges. Primary CTAs, selected conversation rows, active rail tabs, and outgoing message bubbles use monochrome luminance inversion and 3D layer elevation.
- **Dark (Graphite, default):** Neutral obsidian/graphite steps (`#0A0B0D` window bed, `#131418` rail, `#14151A` sidebar/inspector, `#17181D` timeline stage) with crisp `1px` specular top highlights (`inset 0 1px 0`) and soft ambient shadows.
- **Light (Paper):** Crisp alabaster surfaces (`#EAECF0` window bed, `#F5F6F8` rail/sidebar, `#FFFFFF` stage and elevated selected rows) with dark `#141518` primary CTAs.
- **Black (OLED):** True `#000000` canvas and window bed with `#08080A`–`#09090B` islands separated by subtle specular edges (`rgba(255, 255, 255, 0.105)`).

## Component-Level Islands & Native Liquid Glass

- **Spatial Island Grid:** Rail (`60px`), conversation sidebar (`292px`), timeline stage (`1fr`), and optional inspector (`340px`) render as distinct `16px`-rounded islands separated by `8px` gutters beneath a `36px` macOS overlay drag bar (`titleBarStyle: "Overlay"`, traffic lights at `16, 19`).
- **Floating Composer Island:** Docks inside the bottom of the timeline stage with `18px` radius and subtle elevation so the transcript scrolls cleanly behind a gentle fade edge.
- **macOS Native Mode:** On macOS 26+, `macos_glass.rs` mounts an `NSGlassEffectContainerView` beneath the transparent `WKWebView` and tracks every `[data-glass-island]` element with its own `NSGlassEffectView` (falling back to `HudWindow` vibrancy on older macOS). Users can toggle Native Liquid Glass in the rail or Command Palette.

## Icon-Only Rail & UX Laws

- **Icon-Only Navigation Tabs:** Modeled on Muse and ChatGPT desktop, the 4 scope tabs (`All`, `Chats`, `Groups`, `Needs`) omit visible text labels and enlarge crisp monochrome icons to `21px` inside `42px x 42px` squircles with delayed hover tooltips and numeric badges for pending approvals.
- **Click-Outside Dismissal & Keyboard Parity:** Clicking outside the Command Palette (`Cmd/Ctrl+K` toggle), modals, or composer `@mention` / `/` popovers dismisses them cleanly (drag-safe backdrop detection so selecting text never closes a dialog).
