import { useEffect, useState } from "react";
import type { ActiveCall, OutgoingCall } from "../types/core";
import { IconMic, IconMicOff, IconPhoneOff, IconVolume } from "./ActionIcons";
import { Avatar } from "./Avatar";

interface CallHudProps {
  call: ActiveCall | null;
  outgoingCall?: OutgoingCall | null;
  onToggleMute: () => void;
  onToggleSpeaker: () => void;
  onEnd: () => void;
  onCancelOutgoing?: () => void;
}

function formatCallDuration(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function CallHud({
  call,
  outgoingCall = null,
  onToggleMute,
  onToggleSpeaker,
  onEnd,
  onCancelOutgoing,
}: CallHudProps) {
  const [elapsed, setElapsed] = useState(0);

  useEffect(() => {
    if (!call) {
      setElapsed(0);
      return;
    }
    setElapsed(0);
    const id = window.setInterval(() => {
      setElapsed((s) => s + 1);
    }, 1000);
    return () => window.clearInterval(id);
  }, [call?.call_id]);

  if (!call && outgoingCall) {
    return (
      <section
        className="call-hud outgoing"
        role="region"
        aria-label={`Calling ${outgoingCall.participant.display_name}`}
        data-testid="call-hud-outgoing"
        data-glass-island="call-hud"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="call-hud-stage">
          <span className="call-sheet-eyebrow">Hermes Conduit Audio</span>

          <div className="call-avatar-halo call-avatar-pulse">
            <Avatar
              src={outgoingCall.participant.avatar_src}
              name={outgoingCall.participant.display_name}
              seed={`${outgoingCall.participant.gateway_id}:${outgoingCall.participant.profile ?? "default"}`}
              size="xl"
              presence="working"
            />
          </div>

          <div className="call-sheet-identity">
            <h2 className="call-hud-name">Calling {outgoingCall.participant.display_name}…</h2>
            <span className="call-sheet-meta">
              {outgoingCall.participant.gateway_id}
              {outgoingCall.participant.profile ? ` · ${outgoingCall.participant.profile}` : ""}
            </span>
            <span className="call-hud-timer call-hud-timer-pending">Waiting for ring response</span>
          </div>

          <div className="call-hud-controls">
            <button
              type="button"
              className="call-hud-btn end"
              aria-label="Cancel call"
              onClick={onCancelOutgoing}
            >
              <IconPhoneOff size={22} />
            </button>
          </div>
        </div>
      </section>
    );
  }

  if (!call) return null;

  return (
    <section
      className="call-hud"
      role="region"
      aria-label={`Active call with ${call.participant.display_name}`}
      data-testid="call-hud"
      data-glass-island="call-hud"
      data-glass-layer="3"
      data-glass-variant="overlay"
    >
      <div className="call-hud-stage">
        <span className="call-sheet-eyebrow">Hermes Conduit Audio</span>

        <div className="call-avatar-halo">
          <Avatar
            src={call.participant.avatar_src}
            name={call.participant.display_name}
            seed={`${call.participant.gateway_id}:${call.participant.profile ?? "default"}`}
            size="xl"
            presence="online"
          />
        </div>

        <div className="call-sheet-identity">
          <h2 className="call-hud-name">{call.participant.display_name}</h2>
          <span className="call-sheet-meta">
            {call.participant.gateway_id}
            {call.participant.profile ? ` · ${call.participant.profile}` : ""}
          </span>
          <span className="call-hud-timer">{formatCallDuration(elapsed)}</span>
        </div>

        <div className="call-hud-controls">
          <button
            type="button"
            className={call.muted ? "call-hud-btn active" : "call-hud-btn"}
            aria-label={call.muted ? "Unmute microphone" : "Mute microphone"}
            aria-pressed={call.muted}
            onClick={onToggleMute}
          >
            {call.muted ? <IconMicOff size={22} /> : <IconMic size={22} />}
          </button>
          <button
            type="button"
            className={call.speaker ? "call-hud-btn active" : "call-hud-btn"}
            aria-label={call.speaker ? "Speaker on" : "Speaker off"}
            aria-pressed={call.speaker}
            onClick={onToggleSpeaker}
          >
            <IconVolume size={22} />
          </button>
          <button
            type="button"
            className="call-hud-btn end"
            aria-label="End call"
            onClick={onEnd}
          >
            <IconPhoneOff size={22} />
          </button>
        </div>
      </div>
    </section>
  );
}
