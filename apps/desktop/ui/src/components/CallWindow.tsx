import { useEffect, useState } from "react";
import { CallHud } from "./CallHud";
import { CallSheet } from "./CallSheet";
import {
  requestCallSnapshot,
  sendCallAction,
  subscribeCallMessages,
  type CallSnapshot,
} from "../utils/callChannel";

interface CallWindowProps {
  conversationId: string | null;
}

const EMPTY_CALL: CallSnapshot = { active: null, outgoing: null, incoming: null };

/**
 * Standalone call surface for the detached Tauri window. The main window owns the call; this
 * window receives snapshots and sends intents, so both surfaces stay on one state machine.
 */
export function CallWindow({ conversationId }: CallWindowProps) {
  const [call, setCall] = useState<CallSnapshot>(EMPTY_CALL);

  useEffect(() => {
    const unsubscribe = subscribeCallMessages((message) => {
      if (message.role === "main" && message.type === "state") {
        setCall(message.state);
      }
    });
    requestCallSnapshot();
    const close = () => sendCallAction("closed");
    window.addEventListener("beforeunload", close);
    return () => {
      unsubscribe();
      window.removeEventListener("beforeunload", close);
    };
  }, []);

  const participant =
    call.active?.participant ?? call.outgoing?.participant ?? call.incoming?.participant ?? null;
  const title = participant?.display_name ?? "Call";
  const hasCall = Boolean(call.active || call.outgoing || call.incoming);

  return (
    <div className="call-window-shell" data-testid="call-window">
      <div
        className="window-controls-island"
        data-glass-island="window-controls"
        data-glass-layer="1"
        data-glass-variant="window-controls"
        data-glass-interactive="false"
        data-tauri-drag-region
      />
      <header className="call-window-header">
        <span className="call-window-kicker">Conduit call</span>
        <h1>{title}</h1>
        {call.active && <span className="call-window-meta">Connected · {call.active.status}</span>}
      </header>

      {hasCall ? (
        <>
          <CallHud
            call={call.active}
            outgoingCall={call.outgoing}
            onToggleMute={() => sendCallAction("mute")}
            onToggleSpeaker={() => sendCallAction("speaker")}
            onEnd={() => sendCallAction("end")}
            onCancelOutgoing={() => sendCallAction("cancel")}
          />
          <CallSheet
            call={call.incoming}
            onAccept={() => sendCallAction("accept")}
            onDecline={() => sendCallAction("decline")}
          />
        </>
      ) : (
        <div className="call-window-idle" role="status">
          <strong>No call in progress</strong>
          <span>The call will appear here when it starts.</span>
          {conversationId && <span className="call-window-id">Chat {conversationId}</span>}
        </div>
      )}
    </div>
  );
}
