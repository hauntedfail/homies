import { CallHud } from "./CallHud";
import { CallSheet } from "./CallSheet";
import type { CoreBridge } from "../ipc/bridge";
import { useHomiesStore } from "../state/useHomiesStore";

interface CallWindowProps {
  bridge?: CoreBridge;
  conversationId: string | null;
}

/**
 * Standalone call surface for the detached Tauri window. It shares the core event stream with the
 * main window, so a ring accepted here ends the ring in both windows.
 */
export function CallWindow({ bridge, conversationId }: CallWindowProps) {
  const store = useHomiesStore(bridge);
  const conversation = store.snapshot?.conversations.find((c) => c.id === conversationId);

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
        <h1>{conversation?.title ?? "Call"}</h1>
      </header>
      <CallHud
        call={store.activeCall}
        outgoingCall={store.outgoingCall}
        onToggleMute={store.toggleCallMute}
        onToggleSpeaker={store.toggleCallSpeaker}
        onEnd={() => void store.endActiveCall()}
        onCancelOutgoing={store.cancelOutgoingCall}
      />
      <CallSheet
        call={store.incomingCall}
        onAccept={() => void store.acceptIncomingCall()}
        onDecline={() => void store.declineIncomingCall()}
      />
    </div>
  );
}
