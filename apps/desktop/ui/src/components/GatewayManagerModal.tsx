import { useState, type FormEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type { CoreCommand, GatewayAuthMode, GatewayView } from "../types/core";
import { IconClose } from "./Icons";

interface GatewayManagerModalProps {
  open: boolean;
  gateways: GatewayView[];
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function GatewayManagerModal({
  open,
  gateways,
  onClose,
  onDispatch,
}: GatewayManagerModalProps) {
  const [conduitUri, setConduitUri] = useState("");
  const [gwId, setGwId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [authMode, setAuthMode] = useState<GatewayAuthMode>("password");
  const [username, setUsername] = useState("");
  const [secret, setSecret] = useState("");
  const [cfId, setCfId] = useState("");
  const [cfSecret, setCfSecret] = useState("");
  const [linkHost, setLinkHost] = useState("");
  const [linkTarget, setLinkTarget] = useState("");
  const [markOwn, setMarkOwn] = useState(true);
  const [signInSecrets, setSignInSecrets] = useState<Record<string, string>>({});
  const [error, setError] = useState<string | null>(null);
  const dismiss = useModalDismiss(open, onClose);

  if (!open) return null;

  const handleImportUri = async (e: FormEvent) => {
    e.preventDefault();
    if (!conduitUri.trim().startsWith("conduit://connect")) {
      setError("Paste a valid conduit://connect?... deep link URI.");
      return;
    }
    setError(null);
    await onDispatch({
      command: "import_conduit_uri",
      uri: conduitUri.trim(),
      gateway_id: gwId.trim() || undefined,
      display_name: displayName.trim() || undefined,
    });
    setConduitUri("");
    setGwId("");
    setDisplayName("");
  };

  const handleRegister = async (e: FormEvent) => {
    e.preventDefault();
    if (!gwId.trim() || !displayName.trim() || !baseUrl.trim()) {
      setError("Gateway ID, display name, and base URL are required.");
      return;
    }
    setError(null);
    await onDispatch({
      command: "register_gateway",
      endpoint: {
        id: gwId.trim(),
        display_name: displayName.trim(),
        base_http_url: baseUrl.trim(),
        enabled: true,
        auth_mode: authMode,
        username: username.trim() || null,
        cf_access_client_id: cfId.trim() || null,
      },
      secret,
      cf_access_client_secret: cfSecret.trim() || undefined,
    });
    setGwId("");
    setDisplayName("");
    setBaseUrl("");
    setUsername("");
    setSecret("");
    setCfId("");
    setCfSecret("");
  };

  const connected = gateways.filter((g) => g.connected);

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Manage Gateways"
      onMouseDown={dismiss.onBackdropMouseDown}
      onClick={dismiss.onBackdropClick}
    >
      <div
        className="modal-card"
        style={{ width: "min(620px, 94vw)", maxHeight: "86vh", overflowY: "auto" }}
        data-glass-island="modal-gateways"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="row-between">
          <div>
            <h2 className="pane-title">Gateways & Multiplayer Links</h2>
            <span className="pane-subtitle">
              Connect multiple Hermes gateways on one screen and pair them for group chats.
            </span>
          </div>
          <div className="row" style={{ gap: 6 }}>
            <button
              type="button"
              className="btn"
              onClick={() => void onDispatch({ command: "auto_import_local" })}
            >
              Auto-Import Local / Conduit
            </button>
            <button type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
              <IconClose size={15} />
            </button>
          </div>
        </div>

        {error && (
          <div className="banner-alert" role="alert">
            <span>{error}</span>
          </div>
        )}

        <div className="stack">
          {gateways.map((gw) => (
            <div key={gw.gateway_id} className="agent-card">
              <div className="row-between">
                <div className="row" style={{ gap: 8 }}>
                  <strong>{gw.display_name}</strong>
                  <span className={gw.connected ? "status-tag ok" : "status-tag warn"}>
                    {gw.connected ? "LIVE" : gw.connecting ? "CONNECTING" : "OFFLINE"}
                  </span>
                  {gw.rooms_setup_ready && <span className="status-tag accent">ROOMS READY</span>}
                </div>
                <div className="row" style={{ gap: 6 }}>
                  {gw.connected && !gw.rooms_setup_ready && (
                    <button
                      type="button"
                      className="btn"
                      onClick={() =>
                        void onDispatch({
                          command: "setup_gateway_multiplayer",
                          gateway_id: gw.gateway_id,
                        })
                      }
                    >
                      Setup Rooms
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn"
                    onClick={() =>
                      void onDispatch(
                        gw.connected
                          ? { command: "disconnect_gateway", gateway_id: gw.gateway_id }
                          : { command: "connect_gateway", gateway_id: gw.gateway_id },
                      )
                    }
                  >
                    {gw.connected ? "Disconnect" : "Connect"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-danger"
                    onClick={() =>
                      void onDispatch({ command: "remove_gateway", gateway_id: gw.gateway_id })
                    }
                  >
                    Remove
                  </button>
                </div>
              </div>
              <span className="meta-text">
                {gw.base_http_url} · {gw.authenticated_user ?? gw.auth_mode}
                {gw.identity_words.length > 0 ? ` · Words: ${gw.identity_words.join(" ")}` : ""}
              </span>
              {gw.last_error && <span className="status-tag danger">{gw.last_error}</span>}
              {!gw.connected && (
                <div className="row" style={{ gap: 6 }}>
                  <input
                    aria-label={`Password or token for ${gw.display_name}`}
                    className="input"
                    type="password"
                    placeholder="Enter password or token to connect..."
                    value={signInSecrets[gw.gateway_id] ?? ""}
                    onChange={(e) =>
                      setSignInSecrets((prev) => ({
                        ...prev,
                        [gw.gateway_id]: e.target.value,
                      }))
                    }
                  />
                  <button
                    type="button"
                    className="btn btn-accent"
                    disabled={!(signInSecrets[gw.gateway_id] ?? "").trim()}
                    onClick={() => {
                      const secretValue = (signInSecrets[gw.gateway_id] ?? "").trim();
                      if (!secretValue) return;
                      void onDispatch({
                        command: "update_gateway_secret",
                        gateway_id: gw.gateway_id,
                        secret: secretValue,
                      });
                      setSignInSecrets((prev) => ({ ...prev, [gw.gateway_id]: "" }));
                    }}
                  >
                    Sign In
                  </button>
                </div>
              )}
              {gw.links.length > 0 && (
                <div className="row-wrap">
                  {gw.links.map((lk) => (
                    <button
                      key={lk.id}
                      type="button"
                      className="btn-subtle-action"
                      title="Toggle Own Fleet status"
                      onClick={() =>
                        void onDispatch({
                          command: "set_gateway_link_own",
                          gateway_id: gw.gateway_id,
                          link_id: lk.id,
                          own: !lk.own_link,
                        })
                      }
                    >
                      Link {lk.name} ({lk.own_link ? "Own" : lk.status})
                    </button>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>

        {connected.length >= 2 && (
          <div className="agent-card">
            <strong>Link Two Connected Gateways</strong>
            <div className="row" style={{ gap: 6 }}>
              <select
                aria-label="Host gateway"
                className="select"
                value={linkHost || connected[0].gateway_id}
                onChange={(e) => setLinkHost(e.target.value)}
              >
                {connected.map((g) => (
                  <option key={g.gateway_id} value={g.gateway_id}>
                    {g.display_name}
                  </option>
                ))}
              </select>
              <select
                aria-label="Target gateway"
                className="select"
                value={linkTarget || connected[1].gateway_id}
                onChange={(e) => setLinkTarget(e.target.value)}
              >
                {connected.map((g) => (
                  <option key={g.gateway_id} value={g.gateway_id}>
                    {g.display_name}
                  </option>
                ))}
              </select>
            </div>
            <div className="row-between">
              <label className="row" style={{ fontSize: 12 }}>
                <input
                  type="checkbox"
                  checked={markOwn}
                  onChange={(e) => setMarkOwn(e.target.checked)}
                />
                Mark as Own Fleet (enable zero-click auto-join)
              </label>
              <button
                type="button"
                className="btn btn-accent"
                onClick={() =>
                  void onDispatch({
                    command: "link_gateways",
                    host_gateway_id: linkHost || connected[0].gateway_id,
                    target_gateway_id: linkTarget || connected[1].gateway_id,
                    mark_own: markOwn,
                  })
                }
              >
                Link Pair
              </button>
            </div>
          </div>
        )}

        <form className="agent-card" onSubmit={handleImportUri}>
          <strong>Quick Import via Conduit Deep Link</strong>
          <div className="row" style={{ gap: 6 }}>
            <input
              aria-label="Conduit connect URI"
              className="input"
              placeholder="conduit://connect?url=https://...&username=...&password=..."
              value={conduitUri}
              onChange={(e) => setConduitUri(e.target.value)}
            />
            <button type="submit" className="btn btn-accent">
              Import
            </button>
          </div>
        </form>

        <form className="agent-card" onSubmit={handleRegister}>
          <strong>Add Gateway Manually</strong>
          <div className="row" style={{ gap: 6 }}>
            <input
              aria-label="Gateway ID"
              className="input"
              placeholder="Gateway ID (e.g. meari)"
              value={gwId}
              onChange={(e) => setGwId(e.target.value)}
            />
            <input
              aria-label="Display Name"
              className="input"
              placeholder="Display Name"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
            />
          </div>
          <input
            aria-label="Gateway URL"
            className="input"
            placeholder="https://meari.haunted.fail or http://127.0.0.1:9120"
            value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
          />
          <div className="row" style={{ gap: 6 }}>
            <select
              aria-label="Auth mode"
              className="select"
              value={authMode}
              onChange={(e) => setAuthMode(e.target.value as GatewayAuthMode)}
            >
              <option value="password">Username & Password</option>
              <option value="token">Session / Bearer Token</option>
              <option value="auto">Auto</option>
            </select>
            <input
              aria-label="Username"
              className="input"
              placeholder="Username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
            />
            <input
              aria-label="Password or Token"
              className="input"
              type="password"
              placeholder="Password or Token"
              value={secret}
              onChange={(e) => setSecret(e.target.value)}
            />
          </div>
          <div className="row" style={{ gap: 6 }}>
            <input
              aria-label="CF Access Client ID"
              className="input"
              placeholder="Optional CF-Access-Client-Id"
              value={cfId}
              onChange={(e) => setCfId(e.target.value)}
            />
            <input
              aria-label="CF Access Client Secret"
              className="input"
              type="password"
              placeholder="Optional CF-Access-Client-Secret"
              value={cfSecret}
              onChange={(e) => setCfSecret(e.target.value)}
            />
          </div>
          <button type="submit" className="btn btn-accent">
            Save & Connect Gateway
          </button>
        </form>
      </div>
    </div>
  );
}
