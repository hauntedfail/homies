# Addendum 1 — corrections and newly measured facts

## Correction: deliverable filename

`DESIGN.md` in this repo is an existing tracked **design-tokens** document. Do not modify it.
Write your deliverable to **`DESIGN-SESSION-PROMPT.md`**. If you already wrote `DESIGN.md`,
revert that file to its original content and move your work to the new filename.

## Newly measured facts (verified by the orchestrator after the first brief)

1. `crates/homies-hermes/src/session_rpc.rs:189` — `session_create` hardcodes
   `{"source": "gui"}` and sends only `title`, `profile`, `model`, `reasoning`.
   It never sends a `request_id`, so `session.create` cannot dedupe a double click and every
   Homies-created session is indistinguishable from a Hermes-desktop-created one.
2. `crates/homies-core/src/engine_sync.rs:89-93` — the session list is fetched with
   `sessions_list("live", 100, false, None)`: **scope `live` only**, limit 100,
   `include_hidden=false`, no pagination and no `stored` pass. Sessions that exist in the
   store but are not live, hidden/archived sessions, and anything past the first 100 never
   reach the client, which is one concrete way a session visible on another surface can be
   invisible in Homies.
3. `prompt.receipt` is **never called** anywhere in `crates/` (only `admission_id` is
   stored). The gateway's authoritative per-admission status (`queued` / `running` /
   `terminal`, plus the structured terminal result with `include_result=true` and
   `failure_reason` / `failure_retryable`) is therefore unavailable to the UI.
4. Hermes writes the boundary row **without any failure metadata**:
   `gateway/run_turn_persistence.py::_hmwa_close_failed_turn` appends
   `{"role":"assistant","content":notice,"display_kind":"failed_turn"}` and nothing else.
   The provider/reason detail intentionally rides `final_response` instead, so a client that
   only reads the transcript sees an unexplained dead end. Any gateway-side change you
   recommend must state the exact field to add (for example `failure_reason`,
   `failure_retryable`, `admission_id`, `submission_id`) and which surfaces read it.
5. The failed-turn path is taken when the agent result has `failed` set (transient provider
   failure, disk/permission error, etc.): the user row is kept, the boundary row is written,
   and the turn is closed. `context_overflow` failures instead skip persisting the user row.
   So the same notice covers materially different situations and the client cannot tell them
   apart today.
6. A real incident on this host produced `OSError: [Errno 28] No space left on device` from
   the Conduit plugin store during failed-turn handling. Disk exhaustion is one confirmed
   producer of these failures; the design must not assume the failure is always a provider
   fault.

## What changes in the deliverable

Fold facts 1-6 into the diagnosis, the gateway-contract-gap section and the implementation
plan. In the plan, mark every unit as `homies` (client repo) or `hermes` (gateway repo,
implemented separately by the orchestrator) and list the exact files for each. Keep the
existing required properties A-G unchanged.

Still design only: write `DESIGN-SESSION-PROMPT.md` and stop.
