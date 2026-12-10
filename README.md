<p align="center">
  <img src="assets/brand/homies-logo.svg" width="128" alt="Homies logo" />
</p>

# Homies

Homies (`feat/conduit-wrapper`) is a lightweight, privacy-first multi-gateway desktop wrapper for Hermes Agent & Hermes Conduit, preserving Homies' macOS Telegram-like split-view aesthetic and detached floating windows while unifying 1:1 sessions and agent-to-agent Multiplayer group chats on a single screen.

> **Branch note:** Telegram (`tdjson` TDLib) client development remains preserved on `main`. This branch (`feat/conduit-wrapper`) replaces the active desktop backend and UI workflow with a dedicated multi-gateway Hermes Conduit client.

## Core Capabilities

- **All Gateways on One Display:** Connects simultaneously to multiple Hermes gateways (`http`/`https`, local or Cloudflare Access tunnelled) with zero account switching. Filter the unified list by view (`All`, `Chats`, `Groups`, `Needs`) or by gateway on the left rail.
- **Enhanced Multiplayer Group UX (Host + Bridge Deduplication):**
  - Automatically merges host rooms (`groups.list`) and member bridge copies (`/api/plugins/conduit_push/rooms/copies`) by `(authority_gateway_id, room_id)` so a group never disappears or duplicates across accounts.
  - Detects host ownership subject mismatches (`gateway.hosted.owner.v1:<room_id>`) and transparently switches to live Member Copy bridge sync (`BRIDGE COPY` + `SUBJECT BRIDGE` notice) instead of dropping the room.
  - One-click cross-gateway group creation orchestrator handles `/rooms/setup`, peer gateway linking, Own Fleet auto-join, and host room promotion automatically.
- **Telegram-Style Controls & Zero Bloat:** Edge-to-edge split view (`72px` rail, `304px` sidebar, `1fr` timeline, collapsible inspector), `@mention` autocomplete (`@all` + member handles), inline approval/clarify/invite waiting cards, per-member rule controls, `Cmd/Ctrl+K` command palette, `Cmd/Ctrl+F` in-chat search, IME-safe composer, and detached floating windows.
- **Offline-First & Encrypted Local Index:** Argon2id passcode sealing, OS keychain integration, ChaCha20-Poly1305 encrypted SQLite state (`HMX1`), bundled self-hosted `@fontsource-variable/inter` and `@fontsource/ibm-plex-sans-jp` fonts, strict CSP, and zero remote web assets.

## Workspace Architecture

- `crates/homies-security` — OS keystore wrapper, Argon2id KDF, ChaCha20-Poly1305 encrypted vault with secure wipe, and zero-telemetry network policy.
- `crates/homies-hermes` — Direct `hermes-gateway-v1` WS JSON-RPC 2.0 client, HTTP cookie-jar Basic/Token/CF-Access auth (`/auth/password-login` + `/api/auth/ws-ticket`), `groups.*` RPCs, `/api/plugins/conduit_push/*` endpoints, and `conduit://connect` URI parser.
- `crates/homies-core` — UI-agnostic multi-gateway domain engine, SQLite `HMX1` store, room deduplicator/subject bridge, inline waiting aggregator, and 1-click group orchestrator.
- `crates/homies-tdlib` — Legacy TDLib 1.8.71 C FFI crate retained for `main` branch compatibility.
- `apps/desktop/src-tauri` — Thin Tauri v2.13 shell (`window-vibrancy`, strict CSP, floating `chat-*` windows, thin IPC bridge).
- `apps/desktop/ui` — React 19 + TypeScript + Vite desktop shell with `DESIGN.md` tokens (Telegram Blue `#3390EC`, light default + dark graphite theme).

## Documentation

- Technical specification & requirements: [docs/requirements.md](docs/requirements.md)
- Design tokens & UI architecture: [DESIGN.md](DESIGN.md) and [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)
- Agent engineering guide: [AGENTS.md](AGENTS.md)
- Brand: [docs/brand.md](docs/brand.md)

## Development & Verification

```bash
# Format check, clippy lints, and offline Rust tests across all crates
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Frontend typecheck, Vitest suites, and self-contained Vite bundle
pnpm --dir apps/desktop/ui install --frozen-lockfile
pnpm --dir apps/desktop/ui run verify:ui

# Verify zero external URLs/CDNs in compiled HTML bundle
bash scripts/audit-bundle.sh --html apps/desktop/ui/dist/index.html

# Run repository invariant checks
birkin check --run-verify
```
