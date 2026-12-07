# AGENTS.md — Homies Engineering Guide

## Project Purpose

Homies is a lightweight, privacy-first, cross-platform unofficial Telegram desktop client and dual-plane Hermes Agent console.

## Authoritative Docs

- Requirements & architecture spec: [docs/requirements.md](docs/requirements.md)
- Execution plan: [plans/homies-v1/plan.md](plans/homies-v1/plan.md) and [plans/homies-v1/plan.json](plans/homies-v1/plan.json)
- Verification policy: [.birkin/config.yaml](.birkin/config.yaml)

## Workspace Layering (Strict)

1. `crates/homies-security` — Keystore, Argon2id KDF, ChaCha20-Poly1305 vault, secure file wipe, proxy/kill-switch policy. No sibling crate deps.
2. `crates/homies-tdlib` — Direct `tdjson` 1.8.71 C FFI + typed `td_api.tl` subset + `TdTransport` trait. Depends only on `homies-security` (optional) or standalone.
3. `crates/homies-hermes` — Direct `hermes-gateway-v1` WS JSON-RPC 2.0 client + ticket auth. Standalone.
4. `crates/homies-core` — UI-agnostic domain store, reducer, chat/secret-chat/topic/channel/agent-view state, encrypted SQLite index. Depends on `homies-security`, `homies-tdlib`, `homies-hermes`.
5. `apps/desktop/src-tauri` — Thin Tauri v2.13 shell (`window-vibrancy`, strict CSP, IPC commands). Depends only on `homies-core`.
6. `apps/desktop/ui` — Floating glass frontend. Talks only to Tauri IPC; zero remote URLs, zero external fonts/CDNs.

## Non-Negotiable Rules

- Write all repository prose, comments, docs, and commits in plain English.
- Keep source files under 450 lines; split cohesive modules cleanly.
- Never commit secrets, `.env`, API credentials, or hardcoded user-profile paths.
- Never render circular status dots (`rounded-full` status badges/dots); use crisp typographic/geometric indicators and the design tokens defined in `DESIGN.md` (current accent: Telegram Blue `#3390EC`, light theme first).
- Never call TDLib `saveApplicationLogEvent`; always set `ignore_inline_thumbnails=true`, `disable_network_statistics=true`, `disable_top_chats=true`, `use_pfs=true`.
- Keep channel Official Sponsored Messages displayed unmodified per Telegram API ToS 3.3.
- Keep `homies-core` 100% testable offline via mock `TdTransport` and mock WS servers.
