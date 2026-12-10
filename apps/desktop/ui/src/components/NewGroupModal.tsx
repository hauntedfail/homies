import { useState, type FormEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type {
  CoreCommand,
  GatewayView,
  GroupCreationProgress,
  GroupMemberSpec,
} from "../types/core";
import { IconClose } from "./Icons";

interface NewGroupModalProps {
  open: boolean;
  gateways: GatewayView[];
  progress: GroupCreationProgress;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function candidateBots(gateways: GatewayView[]): GroupMemberSpec[] {
  const out: GroupMemberSpec[] = [];
  for (const gw of gateways) {
    if (!gw.connected) continue;
    const profiles =
      gw.profiles.length > 0
        ? gw.profiles
        : [{ name: "default", display_name: gw.display_name, active: true }];
    for (const p of profiles) {
      const handle =
        p.name === "default"
          ? gw.gateway_id
          : `${gw.gateway_id}-${p.name}`.toLowerCase();
      out.push({
        gateway_id: gw.gateway_id,
        profile: p.name,
        handle,
        display_name: p.display_name || `${gw.display_name} (${p.name})`,
      });
    }
  }
  return out;
}

export function NewGroupModal({
  open,
  gateways,
  progress,
  onClose,
  onDispatch,
}: NewGroupModalProps) {
  const [name, setName] = useState("");
  const [hostGatewayId, setHostGatewayId] = useState("");
  const [selectedKeys, setSelectedKeys] = useState<string[]>([]);
  const [markOwnFleet, setMarkOwnFleet] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const dismiss = useModalDismiss(open, onClose);

  if (!open) return null;

  const bots = candidateBots(gateways);
  const connected = gateways.filter((g) => g.connected);
  const effectiveHost = hostGatewayId || connected[0]?.gateway_id || "";

  const toggleBot = (key: string) => {
    setSelectedKeys((prev) =>
      prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key],
    );
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    const chosen = bots.filter((b) =>
      selectedKeys.includes(`${b.gateway_id}:${b.profile}`),
    );
    if (!name.trim()) {
      setError("Group name is required.");
      return;
    }
    if (chosen.length < 2 || chosen.length > 6) {
      setError("Select between 2 and 6 bots.");
      return;
    }
    setError(null);
    await onDispatch({
      command: "create_group",
      name: name.trim(),
      host_gateway_id: effectiveHost || chosen[0].gateway_id,
      members: chosen,
      mark_own_fleet: markOwnFleet,
    });
    setName("");
    setSelectedKeys([]);
    onClose();
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="New Multiplayer Group"
      onMouseDown={dismiss.onBackdropMouseDown}
      onClick={dismiss.onBackdropClick}
    >
      <div
        className="modal-card"
        style={{ width: "min(520px, 94vw)" }}
        data-glass-island="modal-new-group"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="row-between">
          <div>
            <h2 className="pane-title">New Multiplayer Group</h2>
            <span className="pane-subtitle">
              Select 2–6 bots across any connected gateways. Homies handles links & invites automatically.
            </span>
          </div>
          <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
            <IconClose size={15} />
          </button>
        </div>

        {(error || progress.error) && (
          <div className="banner-alert" role="alert">
            <span>{error || progress.error}</span>
          </div>
        )}

        {progress.in_progress && (
          <div className="agent-card" role="status">
            <strong>{progress.step}</strong>
            {progress.detail && <span className="pane-subtitle">{progress.detail}</span>}
          </div>
        )}

        <form className="stack" onSubmit={handleSubmit}>
          <input
            aria-label="Group Name"
            className="input"
            placeholder="Group Name (e.g. Ops Council)"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />

          <div className="row-between">
            <span className="meta-text">Host Gateway</span>
            <select
              aria-label="Host Gateway"
              className="select"
              style={{ width: "60%" }}
              value={effectiveHost}
              onChange={(e) => setHostGatewayId(e.target.value)}
            >
              {connected.map((g) => (
                <option key={g.gateway_id} value={g.gateway_id}>
                  {g.display_name}
                </option>
              ))}
            </select>
          </div>

          <div className="stack" style={{ maxHeight: 240, overflowY: "auto" }}>
            {bots.map((bot) => {
              const key = `${bot.gateway_id}:${bot.profile}`;
              const checked = selectedKeys.includes(key);
              return (
                <label key={key} className="agent-card" style={{ cursor: "pointer" }}>
                  <div className="row-between">
                    <div className="row" style={{ gap: 8 }}>
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() => toggleBot(key)}
                      />
                      <strong>{bot.display_name}</strong>
                      <span className="meta-text">@{bot.handle}</span>
                    </div>
                    <span className="status-tag accent">{bot.gateway_id}</span>
                  </div>
                </label>
              );
            })}
          </div>

          <label className="row" style={{ fontSize: 12 }}>
            <input
              type="checkbox"
              checked={markOwnFleet}
              onChange={(e) => setMarkOwnFleet(e.target.checked)}
            />
            Own Fleet (auto-join linked bots with full capabilities)
          </label>

          <button
            type="submit"
            className="btn btn-accent"
            disabled={progress.in_progress || selectedKeys.length < 2}
          >
            {progress.in_progress ? "Creating Group..." : "Create Group"}
          </button>
        </form>
      </div>
    </div>
  );
}
