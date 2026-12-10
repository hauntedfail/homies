# AGENTS.md — Homies Engineering Guide

## Project Purpose

Homies (on branch `feat/conduit-wrapper`) is a unified multi-gateway Hermes Conduit desktop wrapper with Telegram-grade macOS UX and cross-gateway Multiplayer group orchestration. Telegram TDLib client work remains preserved on `main`.

## Authoritative Docs

- Requirements & architecture spec: [docs/requirements.md](docs/requirements.md)
- Design system & tokens: [DESIGN.md](DESIGN.md) and [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)
- Execution plan archive: [plans/homies-v1/plan.md](plans/homies-v1/plan.md)
- Verification policy: [.birkin/config.yaml](.birkin/config.yaml)

## Workspace Layering (Strict)

1. `crates/homies-security` — Keystore, Argon2id KDF, ChaCha20-Poly1305 vault, secure file wipe, network kill-switch policy. No sibling crate deps.
2. `crates/homies-hermes` — Direct `hermes-gateway-v1` WS JSON-RPC 2.0 client, HTTP cookie-jar Basic/Token/CF-Access auth, `groups.*` RPCs, and `/api/plugins/conduit_push/*` multiplayer endpoints + `conduit://connect` URI parser. Standalone.
3. `crates/homies-core` — UI-agnostic multi-gateway engine, encrypted SQLite index (`HMX1`), cross-gateway room deduplication + subject-mismatch fallback, inline waiting aggregation, and 1-click group orchestrator. Depends on `homies-security` and `homies-hermes`.
4. `crates/homies-tdlib` — Legacy TDLib C FFI transport retained in the workspace for `main` compatibility (`homies-core` and `src-tauri` do not depend on it on `feat/conduit-wrapper`).
5. `apps/desktop/src-tauri` — Thin Tauri v2.13 shell (`window-vibrancy`, strict CSP, detached floating chat windows, IPC bridge). Depends only on `homies-core`.
6. `apps/desktop/ui` — React 19 + TypeScript + Vite desktop shell with bundled self-hosted fonts (`Inter Variable`, `IBM Plex Sans JP`). Talks only to Tauri IPC; zero remote URLs, zero external CDNs.

## Non-Negotiable Rules

- Write all repository prose, comments, docs, and commits in plain English.
- Keep source files under 450 lines; keep `AGENTS.md` under 100 lines.
- Never commit secrets, `.env`, API credentials, or hardcoded user-profile paths.
- Never render circular status dots (`status-dot` or small `rounded-full` dots); use crisp typographic/geometric indicators matching `DESIGN.md`.
- Never call TDLib `saveApplicationLogEvent` inside `crates/homies-tdlib`.
- Keep `homies-core` and UI suites 100% testable offline with mock HTTP/WS servers and `MockCoreBridge`.
