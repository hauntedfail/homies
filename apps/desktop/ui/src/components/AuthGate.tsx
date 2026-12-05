import { useState, type FormEvent } from "react";
import type { AuthorizationState, CoreCommand, DualPlaneHealth } from "../types/core";
import { HomiesMark } from "./HomiesMark";

interface AuthGateProps {
  authState: AuthorizationState;
  health: DualPlaneHealth;
  onDispatch: (command: CoreCommand) => Promise<void>;
  onOpenProxy: () => void;
}

export function AuthGate({ authState, health, onDispatch, onOpenProxy }: AuthGateProps) {
  const [tab, setTab] = useState<"qr" | "phone">("qr");
  const [phone, setPhone] = useState("");
  const [code, setCode] = useState("");
  const [password, setPassword] = useState("");

  const handlePhoneSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!phone.trim()) return;
    await onDispatch({ command: "set_auth_phone", phone_number: phone.trim() });
  };

  const handleCodeSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!code.trim()) return;
    await onDispatch({ command: "submit_auth_code", code: code.trim() });
  };

  const handlePasswordSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!password) return;
    await onDispatch({ command: "submit_auth_password", password });
  };

  return (
    <main className="gate-screen" aria-label="Telegram Authentication">
      <section className="gate-card">
        <div className="row-between">
          <div className="row">
            <HomiesMark size={40} />
            <div>
              <h1 className="pane-title">Homies Desktop</h1>
              <div className="pane-subtitle">Zero-telemetry Telegram client &amp; Hermes console</div>
            </div>
          </div>
          <div className="row">
            <button type="button" className="btn" onClick={onOpenProxy}>
              Proxy {health.proxy_active ? "[ON]" : ""}
            </button>
            <button
              type="button"
              className={health.kill_switch_enabled ? "btn btn-danger" : "btn"}
              onClick={() =>
                void onDispatch({ command: "set_kill_switch", enabled: !health.kill_switch_enabled })
              }
            >
              {health.kill_switch_enabled ? "Kill-Switch ON" : "Kill-Switch"}
            </button>
          </div>
        </div>

        <div className="banner-alert banner-warn" role="note">
          <span>
            <strong>Unofficial Client Disclosure (Telegram API ToS 2.2):</strong> Homies is an independent,
            unofficial Telegram client. Existing Telegram accounts sign in via QR code or phone verification
            code and 2FA cloud password.
          </span>
        </div>

        <div className="row">
          <button
            type="button"
            className={tab === "qr" ? "btn btn-accent" : "btn"}
            onClick={() => setTab("qr")}
          >
            QR Code Login
          </button>
          <button
            type="button"
            className={tab === "phone" ? "btn btn-accent" : "btn"}
            onClick={() => setTab("phone")}
          >
            Phone + 2FA
          </button>
        </div>

        {authState.state === "wait_code" ? (
          <form className="stack" onSubmit={handleCodeSubmit}>
            <label className="pane-subtitle" htmlFor="auth-code-input">
              Enter Telegram login verification code
            </label>
            <input
              id="auth-code-input"
              className="input"
              value={code}
              onChange={(e) => setCode(e.target.value)}
              placeholder="12345"
            />
            <button type="submit" className="btn btn-accent">
              Verify Code
            </button>
          </form>
        ) : authState.state === "wait_password" ? (
          <form className="stack" onSubmit={handlePasswordSubmit}>
            <label className="pane-subtitle" htmlFor="auth-password-input">
              Two-Step Cloud Password {authState.password_hint ? `(Hint: ${authState.password_hint})` : ""}
            </label>
            <input
              id="auth-password-input"
              className="input"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="Enter cloud password"
            />
            <button type="submit" className="btn btn-accent">
              Complete 2FA Sign In
            </button>
          </form>
        ) : tab === "qr" ? (
          <div className="stack">
            {authState.state === "wait_other_device_confirmation" ? (
              <div className="agent-card">
                <div className="row-between">
                  <span className="badge badge-accent">QR ACTIVE</span>
                  <span className="pane-subtitle">Scan in Telegram Settings &gt; Devices</span>
                </div>
                <div className="fp-hex" data-testid="qr-login-link">
                  {authState.link}
                </div>
              </div>
            ) : (
              <p className="pane-subtitle">
                Request a single-use QR login token to authenticate from an existing Telegram mobile session.
              </p>
            )}
            <button
              type="button"
              className="btn btn-accent"
              onClick={() => void onDispatch({ command: "request_qr_login", other_user_ids: [] })}
            >
              Generate QR Login Token
            </button>
          </div>
        ) : (
          <form className="stack" onSubmit={handlePhoneSubmit}>
            <label className="pane-subtitle" htmlFor="auth-phone-input">
              Phone Number (international format)
            </label>
            <input
              id="auth-phone-input"
              className="input"
              value={phone}
              onChange={(e) => setPhone(e.target.value)}
              placeholder="+15550100"
            />
            <button type="submit" className="btn btn-accent">
              Send Verification Code
            </button>
          </form>
        )}
      </section>
    </main>
  );
}
