import type { IncomingCall } from "../types/core";
import { IconPhone, IconPhoneOff } from "./ActionIcons";
import { Avatar } from "./Avatar";

interface CallSheetProps {
  call: IncomingCall | null;
  onAccept: () => void;
  onDecline: () => void;
}

export function CallSheet({ call, onAccept, onDecline }: CallSheetProps) {
  if (!call) return null;

  return (
    <div
      className="call-sheet-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={`Incoming call from ${call.participant.display_name}`}
      data-testid="call-sheet"
    >
      <div
        className="call-sheet-card"
        data-glass-island="call-sheet"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <span className="call-sheet-eyebrow">Hermes Conduit Audio</span>

        <div className="call-avatar-halo">
          <Avatar
            src={call.participant.avatar_src}
            name={call.participant.display_name}
            seed={`${call.participant.gateway_id}:${call.participant.profile ?? "default"}`}
            size="xl"
            presence="working"
          />
        </div>

        <div className="call-sheet-identity">
          <h2 className="call-sheet-name">{call.participant.display_name}</h2>
          <span className="call-sheet-meta">
            {call.participant.gateway_id}
            {call.participant.profile ? ` · ${call.participant.profile}` : ""}
          </span>
          {call.reason && <p className="call-sheet-reason">{call.reason}</p>}
        </div>

        <div className="call-sheet-actions">
          <div className="call-action-col">
            <button
              type="button"
              className="call-circle-btn decline"
              aria-label="Decline call"
              onClick={onDecline}
            >
              <IconPhoneOff size={20} />
            </button>
            <span className="call-action-label">Decline</span>
          </div>
          <div className="call-action-col">
            <button
              type="button"
              className="call-circle-btn accept"
              aria-label="Accept call"
              onClick={onAccept}
            >
              <IconPhone size={20} />
            </button>
            <span className="call-action-label">Accept</span>
          </div>
        </div>
      </div>
    </div>
  );
}
