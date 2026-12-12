# Homies session & prompt integrity — design brief

## Objective

Produce a decision-ready design document (`DESIGN.md`) that makes Homies' session and
prompt/message behaviour **truthful, idempotent, and consistent with every other Hermes
surface**, and that fixes the remaining thinking/working indicator spacing. Design only:
no implementation in this run.

## Product context

Homies is a Tauri 2 + React 19 desktop client for the Hermes Agent gateway. It speaks
JSON-RPC over WebSocket (`crates/homies-hermes`) and drives a local state machine
(`crates/homies-core`) consumed by React (`apps/desktop/ui`). Sibling surfaces of the same
gateway: Hermes desktop/TUI, the Conduit HTTP plugin, and the Telegram bridge. One owner,
several surfaces, one shared session store — a session must be visible and resumable from
any surface.

## Reported symptoms (owner's words, translated)

1. Sending a prompt from Homies displays:
   `Your request was not processed. Send it again if you still want me to carry it out.`
2. UI shows the turn stopped while it keeps running in the background.
3. Other times both the UI and the background work stop completely.
4. Sometimes a message cannot be sent at all, with no usable reason shown.
5. Sessions created or used in Homies are not exposed on the other Hermes surfaces
   (Conduit, Hermes desktop/TUI).
6. Prompt, message and session operations have **no idempotency guarantee**: retries,
   double clicks, reconnects and concurrent surfaces can duplicate or lose work.
7. Feature support around prompt/message/session is incomplete relative to the gateway.
8. Thinking/working output still has uneven whitespace; the owner asked for uniform
   padding and alignment and only part of it landed.

## Measured facts (already verified; re-read the lines, they drift)

- The notice text is written by **Hermes core, not Homies**:
  `~/.hermes/hermes-agent/agent/turn_failure_copy.py:39-45`
  (`FAILED_TURN_NOTICE`, `PARTIAL_FAILED_TURN_NOTICE`, `FAILED_TURN_DISPLAY_KIND = "failed_turn"`),
  written by `agent/conversation_loop.py` and `gateway/run_turn_persistence.py::_hmwa_close_failed_turn`.
  It means "a durable turn closed without an assistant row", not a transport failure.
- Gateway contract (`~/.hermes/hermes-agent/gateway/session_controls.py`):
  - `prompt.submit` requires `session_id` and a client-generated `submission_id` or
    `input_id` (else `invalid_params`). Allowed keys include `text`, `queued`,
    `attachments`, `finite`, `surface`, `display_kind`, `model_override`,
    `turn_author`. The submitter must already be subscribed to that session, else
    `permission_denied` (`\~751-757`).
  - `prompt.receipt(admission_id)` returns the admission status and, with
    `include_result=true`, the structured terminal result (`\~796-800`). It is
    retry-safe by admission id.
  - `session.list` accepts `scope=live|stored`, `limit`, `include_hidden`, and
    title/latest resolution (`\~514-570`).
  - `session.create` accepts `request_id` for staged creation; `session.resume`
    subscribes to a session (`\~421`).
- Homies today:
  - `crates/homies-core/src/engine_messaging.rs` mints a **fresh** `submission_id` per
    attempt, sets `chat.running = true`, and on any error marks the row failed and
    `running = false` (`\~200-232`).
  - It stores `admission_id` and `execution_generation` but **never calls
    `prompt.receipt`**, so after admission the client has no authoritative turn status.
  - Turn sealing lives in `crates/homies-core/src/turn_complete.rs`; the gateway's
    failed-turn notice arrives as an ordinary assistant/service row.
- Thinking UI: `apps/desktop/ui/src/components/ThinkingBubbles.tsx`,
  `WorkingIndicator.tsx`, `ReasoningBubble.tsx`; styles in
  `apps/desktop/ui/src/styles/surfaces.css` (`.thinking-bubbles-dock`,
  `[data-theme="light"] .thinking-bubbles-dock`, `.thinking-bubble-track`) and
  `apps/desktop/ui/src/styles/components.css` (`.thinking-box`).

## Required properties (acceptance level)

A. **Truthful state.** UI state (idle / queued / running / waiting / failed / completed)
   derives from gateway truth — admission, receipt, live events, session rows — never a
   local guess. "UI stopped" must imply "no running turn", and vice versa.
B. **Idempotency.** One user intent = one durable row. Retries, double clicks, reconnects,
   app restarts and concurrent surfaces never duplicate a turn or drop one.
C. **Honest failure surface.** Show the gateway's `failure_reason` / `failure_retryable`,
   distinguish a partial turn (a tool may have run) from an unprocessed one, and offer a
   Retry that reuses the same intent instead of dead-ending.
D. **Cross-surface exposure.** A session created in Homies is an ordinary gateway session
   (same store, same profile, same title/visibility rules) and appears in `session.list`
   for every surface; no private or implicit per-client registry.
E. **Send-path robustness.** After reconnect a send can be retried; an offline send is
   queued or clearly refused; a message never silently disappears.
F. **Feature parity.** Name and close the missing session/message operations the gateway
   already supports: interrupt, queued cancel, resume, rename/archive/hidden,
   attachments, need-input/wait answers.
G. **Uniform geometry.** Thinking, working, reasoning and tool surfaces share one scale:
   same paddings, gaps and left alignment across light / dark / glass / narrow widths.

## Constraints

- Workspace: `/Users/vvx/projekt/rs/homies-promptfix` (git worktree off `origin/main`).
  Edit files there only; read only by relative path; no absolute paths outside it.
- No shell commands, no git, no network access in this run.
- Birkin: source files are capped at 450 lines; move unit tests to `*_test.rs` behind
  `#[cfg(test)] #[path = "..."] mod tests;`.
- Styles must contain no pure white (`#fff`, `rgb(255, 255, 255)`).
- Do not weaken existing tests. Windows CI runs `verify:ui` on a CRLF checkout, so
  stylesheet/source assertions must tolerate CRLF.
- Preserve existing design invariants (floating chrome, one glass theme, semantic message
  surfaces, 4pt chat rhythm).

## Useful commands (for the plan's verification steps only; do not run them)

```
export PATH="$HOME/Library/pnpm:$PATH"
pnpm --dir apps/desktop/ui run verify:ui
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Deliverable

`DESIGN.md` in the workspace root, in this order:

1. **Diagnosis table** — per symptom: the exact failing path (`file:line`), and whether
   the defect is Homies-side, gateway-side, or both.
2. **Turn/session state machine** — states, transitions, the authoritative source for
   each transition, and what the UI renders per state.
3. **Idempotency matrix** — operation × {retry, double click, reconnect, concurrent
   surface}; the key used, where it is stored, and its expiry.
4. **Gateway contract gaps** — calls Homies must make that it does not, plus any gateway
   change that is genuinely required (exact RPC and field).
5. **Cross-surface session exposure** — how a Homies session becomes visible everywhere;
   what Homies must stop doing.
6. **Failure surface design** — `failure_reason` → user copy, retry semantics, partial-turn
   handling.
7. **Thinking/working geometry** — measured current values from the two stylesheets and the
   single scale to adopt.
8. **Implementation plan** — ordered units; each with files, functions, tests, verification
   command and risk; each independently shippable.
9. **Test plan** — unit/integration/UI tests, including a fake gateway that can fail a turn
   after a tool ran, replay a receipt, and serve two surfaces.
10. **Open questions** — only genuine product decisions for the owner.

End by writing the file and stopping. Do not implement.
