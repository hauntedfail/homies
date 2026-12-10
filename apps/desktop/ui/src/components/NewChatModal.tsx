import { useState, type FormEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type { CoreCommand, GatewayView } from "../types/core";
import { IconClose } from "./Icons";

interface NewChatModalProps {
  open: boolean;
  gateways: GatewayView[];
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function NewChatModal({ open, gateways, onClose, onDispatch }: NewChatModalProps) {
  const connected = gateways.filter((g) => g.connected);
  const [gatewayId, setGatewayId] = useState("");
  const [profile, setProfile] = useState("default");
  const [title, setTitle] = useState("");
  const dismiss = useModalDismiss(open, onClose);

  if (!open) return null;

  const activeGwId = gatewayId || connected[0]?.gateway_id || "";
  const activeGw = connected.find((g) => g.gateway_id === activeGwId);
  const profiles = activeGw?.profiles.length
    ? activeGw.profiles
    : [{ name: "default", display_name: "Default", active: true }];

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeGwId) return;
    await onDispatch({
      command: "create_direct_chat",
      gateway_id: activeGwId,
      profile: profile || undefined,
      title: title.trim() || undefined,
    });
    setTitle("");
    onClose();
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="New 1:1 Chat"
      onMouseDown={dismiss.onBackdropMouseDown}
      onClick={dismiss.onBackdropClick}
    >
      <div
        className="modal-card"
        style={{ width: "min(440px, 92vw)" }}
        data-glass-island="modal-new-chat"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="row-between">
          <h2 className="pane-title">New 1:1 Hermes Chat</h2>
          <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
            <IconClose size={15} />
          </button>
        </div>

        <form className="stack" onSubmit={handleSubmit}>
          <select
            aria-label="Gateway"
            className="select"
            value={activeGwId}
            onChange={(e) => setGatewayId(e.target.value)}
          >
            {connected.map((g) => (
              <option key={g.gateway_id} value={g.gateway_id}>
                {g.display_name}
              </option>
            ))}
          </select>

          <select
            aria-label="Profile"
            className="select"
            value={profile}
            onChange={(e) => setProfile(e.target.value)}
          >
            {profiles.map((p) => (
              <option key={p.name} value={p.name}>
                {p.display_name || p.name}
              </option>
            ))}
          </select>

          <input
            aria-label="Chat title"
            className="input"
            placeholder="Optional chat title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />

          <button type="submit" className="btn btn-accent" disabled={!activeGwId}>
            Start Chat
          </button>
        </form>
      </div>
    </div>
  );
}
