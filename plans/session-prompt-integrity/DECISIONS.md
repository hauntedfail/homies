# Decisions taken (owner-delegated)

The design lists four open questions. They are decided here from standing operating policy so
implementation does not stall; each line names the rule it follows and can be overridden.

1. **Offline send policy — queue locally, auto-send on reconnect.**
   A message never silently disappears, so an offline Enter becomes a `QueuedOffline` intent
   with its own expiry (24 h) and a visible Cancel. An expired intent is surfaced, never
   executed late (Element X iOS #6015 is the failure mode being avoided).

2. **Send while a turn is running — queue on the gateway.**
   Enter submits `prompt.submit` with `queued: true` and the composer's primary action stays
   Send; `Stop` is a separate control. This matches the messaging-client behaviour the owner
   asked Homies to reproduce, and keeps one intent per Enter.

3. **Remote gateway attachments before upload support — disable with a reason.**
   On non-loopback gateways the attachment button is disabled with a tooltip that names the
   limit; no silent drop and no base64 fallback that changes model input without consent.
   Upload support stays a separate gateway unit.

4. **Pins — stay local; archive and hidden move to the gateway.**
   The gateway has no documented pin attribute, and inventing one would create a second
   source of truth. Archive/hidden must be gateway state so every surface agrees.
