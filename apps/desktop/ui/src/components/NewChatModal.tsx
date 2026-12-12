import { useEffect, useRef, useState, type FormEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type { CoreCommand, GatewayView } from "../types/core";
import { resolveProfileAvatar } from "../utils/avatars";
import { dedupeGateways } from "../utils/gateways";
import { createClientId } from "../utils/ids";
import { Avatar } from "./Avatar";
import { IconCheck, IconClose } from "./Icons";

interface NewChatModalProps {
  open: boolean;
  gateways: GatewayView[];
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function NewChatModal({ open, gateways, onClose, onDispatch }: NewChatModalProps) {
  const connected = dedupeGateways(gateways).filter((g) => g.connected);
  const [gatewayId, setGatewayId] = useState("");
  const [profile, setProfile] = useState("");
  const [title, setTitle] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submittingRef = useRef(false);
  const requestIdRef = useRef<string | null>(null);
  const dismiss = useModalDismiss(open, onClose);

  useEffect(() => {
    submittingRef.current = false;
    requestIdRef.current = null;
    setSubmitting(false);
    setError(null);
  }, [open]);

  if (!open) return null;

  const preferred =
    connected.find((g) => g.conduit_plugin_available) ?? connected[0] ?? null;
  const activeGw =
    connected.find((g) => g.gateway_id === gatewayId) ?? preferred;
  const activeGwId = activeGw?.gateway_id ?? "";
  const profiles = activeGw?.profiles.length
    ? activeGw.profiles
    : [{ name: "default", display_name: "Default", active: true }];
  const activeProfile =
    profiles.find((p) => p.name === profile)?.name ??
    profiles.find((p) => p.active)?.name ??
    "default";

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!activeGwId || submittingRef.current) return;
    submittingRef.current = true;
    setSubmitting(true);
    setError(null);
    const requestId = requestIdRef.current ?? createClientId();
    requestIdRef.current = requestId;
    try {
      await onDispatch({
        command: "create_direct_chat",
        gateway_id: activeGwId,
        profile: activeProfile || undefined,
        title: title.trim() || undefined,
        intent_id: requestId,
      });
      requestIdRef.current = null;
      setTitle("");
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      submittingRef.current = false;
      setSubmitting(false);
    }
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
        style={{ width: "min(460px, 92vw)" }}
        data-glass-island="modal-new-chat"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="row-between">
          <div>
            <h2 className="pane-title">New 1:1 Chat</h2>
            <span className="pane-subtitle">
              {connected.length > 1
                ? "Pick a Hermes. The best-connected one is already selected."
                : "Start a direct session with the connected Hermes."}
            </span>
          </div>
          <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
            <IconClose size={15} />
          </button>
        </div>

        <form className="stack" onSubmit={handleSubmit}>
          {connected.length === 0 ? (
            <div className="banner-alert" role="alert">No connected gateway.</div>
          ) : connected.length === 1 && activeGw ? (
            <div className="gateway-choice-single">
              <Avatar
                src={resolveProfileAvatar(gateways, activeGw.gateway_id, activeProfile)}
                name={activeGw.display_name}
                seed={activeGw.gateway_id}
                size="sm"
              />
              <span className="gateway-choice-copy">
                <strong>{activeGw.display_name}</strong>
                <span>{activeGw.connected ? "LIVE" : "OFFLINE"}</span>
              </span>
            </div>
          ) : (
            <div className="gateway-choice-grid" role="radiogroup" aria-label="Hermes gateway">
              {connected.map((gw) => {
                const selected = gw.gateway_id === activeGwId;
                return (
                  <button
                    key={gw.gateway_id}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    className={selected ? "gateway-choice selected" : "gateway-choice"}
                    onClick={() => {
                      setGatewayId(gw.gateway_id);
                      setProfile("");
                    }}
                  >
                    <Avatar
                      src={resolveProfileAvatar(gateways, gw.gateway_id, "default")}
                      name={gw.display_name}
                      seed={gw.gateway_id}
                      size="sm"
                    />
                    <span className="gateway-choice-copy">
                      <strong>{gw.display_name}</strong>
                      <span>{gw.profiles.length || 1} agents · {gw.connected ? "LIVE" : "OFFLINE"}</span>
                    </span>
                    {selected && <IconCheck size={13} className="gateway-choice-check" />}
                  </button>
                );
              })}
            </div>
          )}

          {profiles.length > 1 ? (
            <div className="profile-choice-row" role="radiogroup" aria-label="Agent profile">
              {profiles.map((p) => {
                const selected = p.name === activeProfile;
                return (
                  <button
                    key={p.name}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    className={selected ? "profile-choice selected" : "profile-choice"}
                    onClick={() => setProfile(p.name)}
                  >
                    <Avatar
                      src={resolveProfileAvatar(gateways, activeGwId, p.name)}
                      name={p.display_name || p.name}
                      seed={`${activeGwId}:${p.name}`}
                      size="xs"
                    />
                    <span>{p.display_name || p.name}</span>
                  </button>
                );
              })}
            </div>
          ) : (
            <div className="meta-text">
              Agent: {profiles[0]?.display_name || profiles[0]?.name || "Default"}
            </div>
          )}

          <input
            aria-label="Chat title"
            className="input"
            placeholder="Optional name — blank uses the agent name"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
          />

          {error && (
            <div className="banner-alert" role="alert">
              {error}
            </div>
          )}

          <button type="submit" className="btn btn-accent" disabled={!activeGwId || submitting}>
            {submitting ? "Starting…" : "Start chat"}
          </button>
        </form>
      </div>
    </div>
  );
}
