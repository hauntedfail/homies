# Homies — Technical Requirements & Architecture Specification (v1)

- **Status:** Approved by owner for end-to-end execution through release (`2026-12-05`)
- **Target Platforms:** Windows 11 (`x86_64`) and macOS (`aarch64`, `x86_64`)
- **Primary Core Pin:** TDLib `1.8.71` (upstream commit `d18edaa2992e9caf2968d44b5fb8bec52ebd1e66`)
- **Desktop Shell (v1):** Tauri `>=2.13.0` + `window-vibrancy` `0.8.1` over decoupled `homies-core` (UniFFI-ready boundary for optional native macOS SwiftUI shell in v2)

---

## 1. Product Philosophy & Explicit Scope

### Core Principles
1. **Lightweight & fast:** Clean-room Rust core (`homies-core`) with direct `tdjson` FFI, single receive thread, bounded open-chat viewport windowing (initial 100-message window with incremental pagination), and path-based media passing (never base64-piping large binaries over IPC).
2. **Swift-native macOS desktop feel across platforms:** Floating translucent chrome using true OS materials (`LiquidGlass` on macOS 26+, `NSVisualEffectView` on older macOS, `Mica` on Windows 11—explicitly avoiding Windows 11 `Acrylic`/`Blur` due to `22621+` drag/resize performance regressions), airy spacing, the accent and theme tokens defined in `DESIGN.md` (currently Telegram Blue `#3390EC` on a light-first theme), custom geometric SVG brand mark, and zero decorative circular status dots.
3. **Secure, privacy-first, hacker-grade:** Keyboard-first (`Cmd/Ctrl+K` command/chat/topic/agent switcher, `Ctrl+F` debounced in-chat search, `/` slash command bar, vim-friendly list navigation), Japanese/CJK IME rock-solid, zero telemetry, pre-auth proxy & network kill-switch, encrypted local storage + encrypted ephemeral media cache.
4. **First-class Agent Console:** Built explicitly as the owner's primary daily interface for communicating with Hermes Agent sisters alongside normal Telegram chats.

### Complete Chat Feature Scope (In-Scope)
Every Telegram chat primitive must be supported cleanly in `homies-core` and surfaced in the UI:
1. **Authentication & Accounts**
   - QR code login (`requestQrCodeAuthentication`)
   - Phone number + verification code + 2FA cloud password (`setAuthenticationPhoneNumber`, `checkAuthenticationCode`, `checkAuthenticationPassword`)
   - Multi-account isolation (separate TDLib client directories, keystore entries, and active-account switcher)
   - Explicit docs/UI note: third-party clients cannot trigger new-account SMS registration under Telegram's mobile attestation rules; existing accounts authenticate via QR or code + 2FA.
2. **Chat Types & Navigation**
   - Private DMs
   - **Secret Chats (full E2EE lifecycle):** `createNewSecretChat`, incoming handshake acceptance, state transitions (`Pending` / `Ready` / `Closed`), `closeSecretChat`, visual encryption key fingerprint (`key_hash` grid + hex), per-chat self-destruct / auto-delete TTL (`setChatMessageAutoDeleteTime`), screenshot event display (`messageScreenshotTaken`), single-device indicator, and strict local media encryption/shredding.
   - Basic Groups & Supergroups
   - **Supergroup Forum Topics:** `getForumTopics`, `createForumTopic`, `editForumTopic`, `toggleForumTopicIsClosed`, `deleteForumTopic`, General topic (`id = 1`, non-deletable), and topic deletion inference via `updateDeleteMessages` + deleted-topic markers.
   - **Bot Threaded Mode (Private Bot Forums):** `userTypeBot.has_topics`, `allows_users_to_create_topics`, `has_topic_sidebar`, automatic `createForumTopic` before sending when required, graceful recovery from server-side `400 BOT_TOPIC_WRONG_HOME`, and automatic fallback to flat chat when disabled.
   - **Channels:** Read/post (when admin), mute, comment threads (`getMessageThread`), and **mandatory unmodified display of official Sponsored Messages** (`getChatSponsoredMessages` + `viewMessages` / click reporting per Telegram API ToS 3.3).
   - Saved Messages, Chat Folders (`chatFilters`), Main & Archive lists, Pinned chats, Per-chat mute/notification toggles, Unread badges/counts, Draft sync (`setChatDraftMessage`).
3. **Full Messaging & Rich Content**
   - Text & complete `FormattedText` entities: bold, italic, underline, strikethrough, spoiler, inline code, fenced code blocks with syntax highlighting & copy button, blockquotes (including expandable quotes), custom emoji fallback, text URLs, mentions, hashtags, bot commands.
   - Message actions: Send, Reply, Quote-reply, Forward (single & batch, with/without sender/caption), Edit, Delete (for self / revoke for all), Pin / Unpin, Scheduled messages (`sendMessage` with schedule date + view/edit/cancel scheduled queue), Reactions (`addMessageReaction` / `removeMessageReaction`), Read receipts (honest, never spoofed).
   - Rich message payloads: Photos, Videos, Animations/GIFs, Voice notes (playback with waveform + speed toggle), Audio, Documents/Files (progress + cancel + reveal/save), Stickers (static/WebP/animated fallback), Polls & Quizzes (vote, retract, close, view results), Locations/Venues (display), Link Previews (opt-in/configurable), Service messages (member join/leave, title/photo change, pin, topic create/edit/close, secret chat TTL/screenshot).
   - Interactive Bot UX: Inline Keyboards (`getCallbackQueryAnswer`, URL buttons, switch-inline), Reply Keyboard Markup, Slash command autocomplete (`botCommands`), Live Streaming Bot Drafts (`updatePendingTextMessage` rendered smoothly in-place without collapse/flicker), and `RichMessage` (`<tg-thinking>` collapsible reasoning blocks).
   - Search: Global chat/message/topic/agent search (`Cmd/Ctrl+K`), in-chat search (`Ctrl+F` with `900 ms` debounce), and jump-to-message with highlight.

### Explicit Non-Goals (Omitted by Design)
- Voice & video calls (VoIP / WebRTC / Group Calls / Livestreams)
- Standalone Contacts manager & phonebook sync
- Telegram Stories
- Telegram Stars / Gifts / Collectible marketplace UI
- Bloated legacy settings surfaces (themes marketplace, chat backgrounds store, sticker packs store, ad-hoc Mini App browser)
- Any ghost mode, stealth read-receipt suppression, unconsented automated account actions, or chat scraping for ML training (prohibited by Telegram API ToS 1.4 / 1.5)

---

## 2. Dual-Plane Agent View Architecture

Homies provides a dedicated **Agent View** alongside normal Telegram chat folders without running any local VM:

### Plane A — Telegram Native Bot Plane (TDLib `1.8.71`)
- Dedicated Agent Rail grouping configured bot peers (e.g., Hermes sisters) and their private-chat Forum Topics (`has_topic_sidebar`) or linked Supergroup topics.
- Client-side **flicker-free draft diffing** for `updatePendingTextMessage` and `RichMessage` (`<tg-thinking>` rendered as a collapsible reasoning block), solving official Telegram Desktop's draft collapse/flicker issue (`NousResearch/hermes-agent#26157`).
- Coalesced display of split long bot replies, native inline keyboard rendering (for `clarify` prompts), and clean Markdown table + code diff rendering.

### Plane B — Direct Hermes Fleet Plane (`hermes-gateway-v1`)
- Multi-agent fleet registry storing user-configured Hermes endpoints (loopback or Tailscale/SSH-tunneled `ws://` / `wss://`, bearer/session token stored in OS keystore).
- Speaks Hermes' official **NDJSON JSON-RPC 2.0 over `/api/ws`** (`Sec-WebSocket-Protocol: hermes-gateway-v1`):
  - **Auth ticket minting:** Uses `POST /api/webapp/socket-ticket?socket=gateway` with `X-Hermes-Session-Token` (avoiding the known `#164024` dual-ticket-store bug in `hermes gateway attach --json`), passing the single-use 30s ticket via second subprotocol `hermes-gateway-ticket.<ticket>`.
  - **Handshake:** Waits for `gateway.ready`, immediately sends `client.capabilities` with `{"server_requests": true}` so interactive prompts work natively.
  - **Live streaming:** Consumes `message.delta`, `thinking.delta`, `tool.call` / `tool.result`, run lifecycle events, and enforces `<45s` heartbeat (`30s` send deadline).
  - **Interactive server requests (`srq-<n>`):** Renders native floating approval cards for `approval`, `clarify`, `sudo`, and `secret` prompts, plus `request.cancel`.
  - **Fleet observability:** Calls `profiles.list`, `session.transcript` (cursor-paginated, `<=2 MiB/page`), and `subagent.{list,tail,steer,interrupt}`.
- **Plane Independence:** Failures in Plane A (Telegram server errors, proxy off, or offline) never disrupt Plane B, and vice versa.

---

## 3. Security, Privacy & Compliance Requirements

1. **TDLib Privacy & Zero-Telemetry Startup Options (Enforced Before Auth):**
   - Pre-auth `addProxy` (SOCKS5 / HTTP / MTProxy) and `setNetworkType(networkTypeNone)` kill-switch.
   - Hardcoded privacy options:
     - `disable_network_statistics = true`
     - `disable_persistent_network_statistics = true`
     - `disable_top_chats = true`
     - `ignore_inline_thumbnails = true`
     - `ignore_file_names = true`
     - `use_pfs = true`
     - `use_storage_optimizer = true`
   - `saveApplicationLogEvent` is forbidden across the entire codebase (enforced by Birkin regex rule).
2. **Encryption at Rest & TDLib Media Caveat Remediation:**
   - TDLib SQLite DB encrypted via SQLCipher (`database_encryption_key` retrieved from OS Keychain / Windows Credential Manager, optionally wrapped by an Argon2id user passcode).
   - **Media Vault:** Because TDLib writes downloaded files (including Secret Chat media) plaintext to disk, Homies disables auto-download by default. When a user views a Secret Chat media item (or protected media), `homies-security` ingests the file into a ChaCha20-Poly1305 encrypted blob store, securely overwrites and unlinks TDLib's plaintext temp file (`deleteFile` + zero-overwrite), and purges decrypted temp buffers on window lock/exit.
   - Local Homies metadata/agent index uses `rusqlite` with column-level ChaCha20-Poly1305 sealing (`HMX1` header + AAD binding, `PRAGMA secure_delete = ON`, `PRAGMA quick_check` startup salvage).
3. **Tauri v2 WebView Hardening:**
   - Pin Tauri `>=2.13.0` (`GHSA-7gmj-67g7-phm9` patched since `2.11.1`).
   - Strict opt-in CSP: `default-src 'self'; img-src 'self' asset: https://asset.localhost data: blob:; media-src 'self' asset: https://asset.localhost blob:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-src 'none'; object-src 'none';`.
   - Zero remote origins, zero external fonts/CDNs, zero untrusted iframes (`CVE-2024-35222`).
   - Narrow `assetProtocol.scope` restricted solely to Homies' managed media cache directory.
4. **Telegram API ToS Compliance:**
   - Dedicated `TELEGRAM_API_ID` / `TELEGRAM_API_HASH` injected via build env/GitHub Secrets (never committed, never using published sample credentials).
   - Prominent unofficial disclosure in README & About panel (ToS 2.2), name "Homies" + bespoke logo (ToS 2.3/2.4).
   - Unmodified Channel Sponsored Messages display (ToS 3.3).
   - Explicit per-chat consent scope for any agent action interacting with Telegram chats (ToS 1.4/1.5).

---

## 4. Workspace & Module Boundaries

```text
homies/
  Cargo.toml                      # Rust workspace manifest
  AGENTS.md                       # Concise repo entry doc
  README.md
  .birkin/config.yaml             # Architecture & invariant rules
  docs/requirements.md            # This specification
  plans/homies-v1/                # Fly-Face plan.md + plan.json
  crates/
    homies-security/              # Keystore, Argon2id, ChaCha20-Poly1305 vault, wipe, proxy policy
    homies-tdlib/                 # Direct tdjson 1.8.71 FFI, typed td_api subset, TdTransport trait + mock
    homies-hermes/                # hermes-gateway-v1 WS JSON-RPC client, ticket auth, fleet registry
    homies-core/                  # UI-agnostic domain engine, reducer, SQLite encrypted store, UniFFI-ready API
  apps/
    desktop/
      src-tauri/                  # Thin Tauri v2.13 shell (LiquidGlass/Mica, CSP, IPC commands)
      ui/                         # Vite + TypeScript + React/Solid floating-glass UI
  scripts/
    build-tdlib.sh                # Pinned TDLib 1.8.71 LTO build script (macOS/Linux)
    build-tdlib.ps1               # Pinned TDLib 1.8.71 LTO + /MT build script (Windows)
    audit-bundle.sh               # Mach-O / PE dependency & rpath verification
  .github/workflows/
    ci.yml                        # Rust fmt/clippy/test, UI typecheck/test, Birkin check, cross-OS compile
    release.yml                   # Tag-driven Win x64 (.msi/.zip) + macOS (.dmg/.app) + TDLib 1.8.71 + SHA256SUMS
```

---

## 5. Toolchain, Verification & Release Plan

- **Local Development (Windows host):**
  - Core Rust crates (`homies-security`, `homies-tdlib`, `homies-hermes`, `homies-core`) build and execute full offline unit & integration suites under `cargo test --workspace` using the installed Rust toolchain (`~/.cargo/bin`) and mock transports.
  - UI (`apps/desktop/ui`) builds, typechecks, and runs Vitest component/state tests under `pnpm`.
  - Birkin (`birkin check --run-verify` + `birkin prove`) validates invariants, file-size limits, layer dependencies, and anti-slop UI constraints.
- **Cross-Platform CI & Release (GitHub Actions on `hauntedfail/homies`):**
  - `ci.yml` verifies Rust workspace tests, UI typecheck/tests/build, Tauri v2 full desktop build on `windows-latest` (MSVC) and `macos-latest` (arm64), and bundle audits on every push/PR.
  - `release.yml` builds pinned TDLib `1.8.71` (`d18edaa2992e9caf2968d44b5fb8bec52ebd1e66`, cached by commit SHA) with LTO, bundles `tdjson` into Windows x64 (`.msi` + portable `.zip`) and macOS arm64/x64 (`.dmg` + `.app`), runs PE/Mach-O audits, generates `SHA256SUMS.txt`, and publishes an unsigned GitHub Release with explicit trust-model release notes.
- **Signing & Credentials Boundary:**
  - `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` live exclusively in GitHub Actions Secrets / local `.env` (never committed).
  - v1 ships unsigned artifacts with published SHA-256 checksums; Apple Developer ID notarization and Windows Authenticode signing remain opt-in secrets for future signed releases.
