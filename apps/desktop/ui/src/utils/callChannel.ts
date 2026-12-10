import type { ActiveCall, IncomingCall, OutgoingCall } from "../types/core";

/** The main window owns call state; the detached call window only renders it and sends intents. */
export interface CallSnapshot {
  active: ActiveCall | null;
  outgoing: OutgoingCall | null;
  incoming: IncomingCall | null;
}

export type CallAction =
  | "accept"
  | "decline"
  | "end"
  | "cancel"
  | "mute"
  | "speaker"
  | "closed";

type CallMessage =
  | { role: "main"; type: "state"; state: CallSnapshot }
  | { role: "call"; type: "ready" }
  | { role: "call"; type: "action"; action: CallAction };

const TAURI_EVENT = "homies://call";
const CHANNEL_NAME = "homies-call";

let broadcastChannel: BroadcastChannel | null = null;

function isTauri(): boolean {
  return typeof window !== "undefined" && typeof window.__TAURI_INTERNALS__ !== "undefined";
}

function channel(): BroadcastChannel | null {
  if (typeof BroadcastChannel === "undefined") return null;
  if (!broadcastChannel) broadcastChannel = new BroadcastChannel(CHANNEL_NAME);
  return broadcastChannel;
}

async function sendTauri(message: CallMessage): Promise<void> {
  const { emit } = await import("@tauri-apps/api/event");
  await emit(TAURI_EVENT, message);
}

function send(message: CallMessage): void {
  if (isTauri()) {
    void sendTauri(message).catch(() => undefined);
    return;
  }
  channel()?.postMessage(message);
}

export function publishCallState(state: CallSnapshot): void {
  send({ role: "main", type: "state", state });
}

export function requestCallSnapshot(): void {
  send({ role: "call", type: "ready" });
}

export function sendCallAction(action: CallAction): void {
  send({ role: "call", type: "action", action });
}

/**
 * Subscribe to call traffic. The returned cleanup can safely be called while a Tauri listener is
 * still being attached.
 */
export function subscribeCallMessages(handler: (message: CallMessage) => void): () => void {
  if (isTauri()) {
    let unlisten: (() => void) | null = null;
    let cancelled = false;
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const remove = await listen<CallMessage>(TAURI_EVENT, (event) => handler(event.payload));
      if (cancelled) remove();
      else unlisten = remove;
    })();
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }

  const bc = channel();
  if (!bc) return () => undefined;
  const onMessage = (event: MessageEvent<CallMessage>) => handler(event.data);
  bc.addEventListener("message", onMessage);
  return () => bc.removeEventListener("message", onMessage);
}
