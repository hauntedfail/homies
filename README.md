# Homies

Homies is a lightweight, privacy-first, cross-platform unofficial desktop client for Telegram and an integrated dual-plane console for Hermes Agent fleets.

> **Unofficial Client Disclosure (Telegram API Terms of Service 2.2):**
> Homies uses the Telegram API via TDLib (`tdjson`) and is an independent, unofficial client not affiliated with or endorsed by Telegram Messenger LLP.

## Philosophy

- **Chat-native, zero bloat:** Complete coverage of Telegram chat capabilities—DMs, E2EE Secret Chats, Groups, Supergroups, Forum Topics, Bot Threaded Mode, Channels (including official Sponsored Messages per ToS 3.3), Saved Messages, Folders, Media, Polls, Reactions, Inline Keyboards, Live Drafts, Rich Messages, and Search—without VoIP/calls, contact managers, stories, or gifts.
- **Swift-macOS aesthetic across platforms:** Floating translucent surfaces backed by native OS materials (`LiquidGlass` / `NSVisualEffectView` on macOS, `Mica` on Windows 11), keyboard-first navigation (`Cmd/Ctrl+K`, `Ctrl+F`, `/` command bar), and crisp Japanese/CJK IME support.
- **Dual-Plane Agent View:**
  - **Plane A (Telegram / TDLib 1.8.71):** Smooth in-place rendering of bot live drafts (`updatePendingTextMessage`) and `RichMessage` (`<tg-thinking>`), Bot Threaded Mode sidebars, and inline callback buttons.
  - **Plane B (Hermes Direct / `hermes-gateway-v1`):** Optional direct WebSocket JSON-RPC 2.0 connection to Hermes agents with live `message.delta`, `thinking.delta`, `tool.*` streams, interactive `approval` / `clarify` / `sudo` / `secret` prompts, and subagent inspection—zero local VM required.
- **Security & privacy by default:**
  - SQLCipher-encrypted TDLib database keyed via OS Keychain / Windows Credential Manager (with optional Argon2id user passcode).
  - Mitigation for TDLib's plaintext media disk storage: auto-download disabled by default, `ignore_inline_thumbnails=true`, and encrypted short-lived media cache with secure overwrite on close (especially for Secret Chat media).
  - Zero telemetry: pre-auth SOCKS5/HTTP/MTProxy configuration, network kill-switch, network statistics & top chats disabled, `saveApplicationLogEvent` never called, 100% bundled local assets, strict CSP.

## Architecture

- `crates/homies-tdlib` — Direct `tdjson` 1.8.71 C FFI (`libloading`), single receive thread, monotonic sequence correlation, typed Rust subset of `td_api.tl`, and mockable `TdTransport` trait.
- `crates/homies-security` — OS keystore wrapper, Argon2id KDF, ChaCha20-Poly1305 encrypted cache/media vault with secure wipe, and zero-telemetry network guard.
- `crates/homies-hermes` — Direct `hermes-gateway-v1` NDJSON JSON-RPC 2.0 WebSocket client with HTTP socket-ticket auth flow and multi-agent fleet registry.
- `crates/homies-core` — UI-agnostic domain engine, reducer, SQLite encrypted local index, and UniFFI-ready boundary (enabling a future native macOS SwiftUI shell without modifying protocol code).
- `apps/desktop/src-tauri` — Hardened Tauri `2.13.0` shell (`window-vibrancy` `0.8.1`, strict CSP, narrow `$APPLOCALDATA/media-cache/**` `assetProtocol` scope, custom icons, thin IPC bridge).
- `apps/desktop/ui` — React 19 + TypeScript + Vite edge-to-edge frontend with the `DESIGN.md` design tokens (Telegram Blue, light theme first with a dark toggle) and custom SVG brand mark.

## Documentation & Plans

- Technical specification & requirements: [docs/requirements.md](docs/requirements.md)
- Design system & visual invariants: [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)
- Active execution plan: [plans/homies-v1/plan.md](plans/homies-v1/plan.md)
- Agent orientation: [AGENTS.md](AGENTS.md)

## Development & Verification

### Credentials & Login

Homies requires your own Telegram API credentials (`TELEGRAM_API_ID` and `TELEGRAM_API_HASH`) obtained from `https://my.telegram.org`. Copy `.env.example` to `.env` (never commit `.env`) or inject them at build time. Third-party clients cannot trigger SMS account registration under modern mobile attestation; Homies supports QR code login and phone code + 2FA login for existing accounts.

### Running Tests & Local Builds

```bash
# Rust workspace lint and offline test suite (security, tdlib, hermes, core, desktop shell)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Frontend typecheck, Vitest suite, and self-contained Vite production build
pnpm --dir apps/desktop/ui install --frozen-lockfile
pnpm --dir apps/desktop/ui run verify:ui

# Build pinned TDLib 1.8.71 (LTO enabled) for live Telegram transport
bash scripts/build-tdlib.sh --out-dir build/tdlib        # macOS / Linux
pwsh -File scripts/build-tdlib.ps1 -OutDir build/tdlib   # Windows x64 (requires vcpkg)
```

## Releases & Unsigned Trust Model (v1)

Tag pushes (`v*`) trigger `.github/workflows/release.yml`, which builds pinned TDLib `1.8.71` (`d18edaa2992e9caf2968d44b5fb8bec52ebd1e66`) with LTO, audits Mach-O/PE library dependencies via `scripts/audit-bundle.sh`, packages space-free Windows (`.msi`, portable `.zip`) and macOS (`.dmg`, `.app.tar.gz`) assets with LF `SHA256SUMS.txt`, and creates a draft GitHub Release.

v1 builds are distributed **unsigned** (no paid Apple Developer ID or Windows Authenticode certificate). Always verify downloaded assets against `SHA256SUMS.txt` before bypassing macOS Gatekeeper (`xattr -dr com.apple.quarantine /Applications/Homies.app`) or Windows SmartScreen.
