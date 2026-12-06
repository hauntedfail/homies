import { useState, type FormEvent } from "react";
import { createPortal } from "react-dom";
import type { CoreCommand, DualPlaneHealth, ProxyConfig, ProxyKind } from "../types/core";

interface ProxyModalProps {
  open: boolean;
  health: DualPlaneHealth;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

type ProxyProtocol = "socks5" | "http" | "mt_proto";

export function ProxyModal({ open, health, onClose, onDispatch }: ProxyModalProps) {
  const [protocol, setProtocol] = useState<ProxyProtocol>("socks5");
  const [server, setServer] = useState("127.0.0.1");
  const [port, setPort] = useState("1080");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [httpOnly, setHttpOnly] = useState(false);
  const [secret, setSecret] = useState("");
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    const parsedPort = Number(port);
    if (!server.trim() || !Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
      setError("Enter a valid proxy host and TCP port between 1 and 65535.");
      return;
    }

    let kind: ProxyKind;
    if (protocol === "socks5") {
      kind = {
        type: "socks5",
        username: username.trim() || null,
        password: password || null,
      };
    } else if (protocol === "http") {
      kind = {
        type: "http",
        username: username.trim() || null,
        password: password || null,
        http_only: httpOnly,
      };
    } else {
      if (!secret.trim()) {
        setError("MTProxy requires a hex or base64 secret.");
        return;
      }
      kind = { type: "mt_proto", secret: secret.trim() };
    }

    setError(null);
    const proxy: ProxyConfig = {
      server: server.trim(),
      port: parsedPort,
      kind,
      enabled: true,
    };
    await onDispatch({ command: "add_proxy", proxy });
    onClose();
  };

  return createPortal(
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Network and Proxy Policy"
      onClick={onClose}
    >
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="row-between">
          <div>
            <h2 className="pane-title">Pre-Auth Proxy &amp; Kill-Switch</h2>
            <div className="pane-subtitle">Applied before any Telegram DC connection is opened</div>
          </div>
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Close
          </button>
        </div>

        <div className="agent-card">
          <div className="row-between">
            <div>
              <strong>Network Kill-Switch</strong>
              <div className="pane-subtitle">Forces TDLib into networkTypeNone (zero outbound packets)</div>
            </div>
            <button
              type="button"
              className={health.kill_switch_enabled ? "btn btn-danger" : "btn"}
              onClick={() =>
                void onDispatch({ command: "set_kill_switch", enabled: !health.kill_switch_enabled })
              }
            >
              {health.kill_switch_enabled ? "Kill-Switch: ON" : "Kill-Switch: OFF"}
            </button>
          </div>
        </div>

        {error && (
          <div className="banner-alert" role="alert">
            <span>{error}</span>
          </div>
        )}

        <form className="stack" onSubmit={handleSave}>
          <label className="stack">
            <span className="pane-subtitle">Proxy Protocol</span>
            <select
              className="select"
              value={protocol}
              onChange={(e) => setProtocol(e.target.value as ProxyProtocol)}
            >
              <option value="socks5">SOCKS5</option>
              <option value="http">HTTP / HTTPS</option>
              <option value="mt_proto">MTProxy</option>
            </select>
          </label>

          <div className="row">
            <label className="stack" style={{ flex: 2 }}>
              <span className="pane-subtitle">Server Host</span>
              <input
                className="input"
                value={server}
                onChange={(e) => setServer(e.target.value)}
                placeholder="127.0.0.1"
              />
            </label>
            <label className="stack" style={{ flex: 1 }}>
              <span className="pane-subtitle">Port</span>
              <input
                className="input"
                value={port}
                onChange={(e) => setPort(e.target.value)}
                placeholder="1080"
              />
            </label>
          </div>

          {protocol === "mt_proto" ? (
            <label className="stack">
              <span className="pane-subtitle">MTProxy Secret</span>
              <input
                className="input"
                type="password"
                value={secret}
                onChange={(e) => setSecret(e.target.value)}
                placeholder="Hex or Fake-TLS secret"
              />
            </label>
          ) : (
            <>
              <div className="row">
                <label className="stack" style={{ flex: 1 }}>
                  <span className="pane-subtitle">Username (optional)</span>
                  <input
                    className="input"
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                  />
                </label>
                <label className="stack" style={{ flex: 1 }}>
                  <span className="pane-subtitle">Password (optional)</span>
                  <input
                    className="input"
                    type="password"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                  />
                </label>
              </div>
              {protocol === "http" && (
                <label className="row">
                  <input
                    type="checkbox"
                    checked={httpOnly}
                    onChange={(e) => setHttpOnly(e.target.checked)}
                  />
                  <span className="pane-subtitle">Restrict proxy to plain HTTP-only requests</span>
                </label>
              )}
            </>
          )}

          <div className="row-between">
            <span className="badge badge-accent">
              {health.proxy_active ? "PROXY ACTIVE" : "DIRECT MODE"}
            </span>
            <button type="submit" className="btn btn-accent">
              Install Pre-Auth Proxy
            </button>
          </div>
        </form>
      </div>
    </div>,
    document.body,
  );
}
