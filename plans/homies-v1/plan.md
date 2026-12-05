# Execution Plan: Homies v1 (Clean-Room Lightweight Cross-Platform Telegram Desktop & Hermes Console)

- **Plan ID:** `homies-v1`
- **Date:** `2026-12-05`
- **Intent:** `implement` (authorized by owner end-to-end through release)
- **Authoritative Spec:** [docs/requirements.md](../../docs/requirements.md)

## Architecture Rationale & Defaults Chosen

1. **Direct `tdjson` 1.8.71 FFI (`crates/homies-tdlib`) over wrapper crates or pure-Rust MTProto:**
   - `tdlib-rs` v1.4.0 is dormant since `2026-04-12` (TDLib `1.8.61`) and lacks `RichMessage`, `has_topic_sidebar`, and HTML Widgets.
   - `grammers` omits encrypted local DB, message caching, and Secret Chat / Bot Forum state machines.
   - Direct `tdjson` FFI with a single receive thread and a hand-written typed `td_api.tl` subset delivers full Telegram chat coverage (including full E2EE Secret Chats, Forum Topics, Bot Threaded Mode, and Channels + Sponsored Messages) without VoIP/contacts/stories bloat.
2. **Decoupled Rust Core (`crates/homies-core`) + Tauri v2.13 Shell (`apps/desktop`) for v1:**
   - As of `2026-12-05`, GPUI (`zed#67282`, `zed#64850`, `gpui-kit#4181`), Slint (`slint#4121`, `slint#10861`), Iced (`iced#3189`), and Blitz (`blitz#119`) all carry unresolved Windows 11 Japanese IME and/or native glass backdrop issues.
   - Pairing a strict UI-agnostic `homies-core` (UniFFI-ready) with a thin Tauri `>=2.13.0` + `window-vibrancy` `0.8.1` shell (`LiquidGlass` on macOS 26+, `Mica` on Windows 11) gives immediate cross-platform delivery with native Japanese IME, strict CSP, and a clean upgrade path to native macOS SwiftUI in v2.
3. **Dual-Plane Agent View:**
   - Plane A renders Telegram bot chats/threads with flicker-free in-place draft diffing (`updatePendingTextMessage`, `RichMessage` `<tg-thinking>`).
   - Plane B connects directly to Hermes sisters via `hermes-gateway-v1` WebSocket JSON-RPC 2.0 using the `POST /api/webapp/socket-ticket?socket=gateway` auth flow (working around upstream `#164024`), bypassing Telegram's per-peer draft throttling with zero local VM.
4. **Security & Compliance Defaults:**
   - TDLib SQLCipher DB key stored in OS keystore + optional Argon2id passcode.
   - TDLib plaintext media caveat mitigated via auto-download off, `ignore_inline_thumbnails=true`, and ChaCha20-Poly1305 encrypted short-lived media vault with zero-overwrite wipe on close (mandatory for Secret Chat media).
   - Pre-auth proxy & network kill-switch, zero telemetry (`saveApplicationLogEvent` banned by Birkin), unmodified Channel Sponsored Messages (ToS 3.3).
5. **Release & Signing Defaults:**
   - Repository: `hauntedfail/homies` (`Private`).
   - CI & Release: GitHub Actions builds Windows x64 (`.msi` + portable `.zip`) and macOS arm64/x64 (`.dmg` + `.app`) bundling pinned TDLib `1.8.71` (`d18edaa2992e9caf2968d44b5fb8bec52ebd1e66`), publishing draft GitHub Releases with LF `SHA256SUMS.txt` and explicit unsigned trust-model notes.

## Worker Model Selection (Verified via `select-worker.sh`)

- `implement` (L): `hermes:group/astral:high` (Codex family, GPT-6.2 Astra; fallback `group/sun:xhigh`, `group/makima:high`)
- `frontend` (L): `hermes:group/kafka:xhigh` (Claude family) or `hermes:group/makima:high`
- `review` (L, cross-family independent of `codex` implementer): `hermes:group/kafka:xhigh` (Claude family) or `hermes:group/lvmh:high` (Gemini family)

## Execution Waves

- **Wave 1 (Parent / Bootstrap):** `t1` — Workspace scaffold (`Cargo.toml`, crate stubs, `.env.example`)
- **Wave 2 (Parallel, Disjoint Paths):** `t2` (`homies-security`), `t3` (`homies-tdlib`), `t4` (`homies-hermes`)
- **Wave 3 (Sequential Integration):** `t5` (`homies-core` domain engine, Secret Chat + full chat + Dual-Plane Agent View + encrypted SQLite index)
- **Wave 4 (UI & Shell):** `t6` (`apps/desktop/ui` floating glass frontend) -> `t7` (`apps/desktop/src-tauri` Tauri v2.13 shell)
- **Wave 5 (Build Scripts, CI & Release):** `t8` (TDLib 1.8.71 LTO build scripts, bundle audits, GitHub Actions CI & Release workflows, Birkin proof/check, cross-family review)
