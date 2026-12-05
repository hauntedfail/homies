import { useState } from "react";
import type {
  AccountView,
  ChatFolderInfo,
  ChatList,
  CoreCommand,
  DualPlaneHealth,
  PlaneMode,
} from "../types/core";
import { HomiesMark } from "./HomiesMark";

interface AccountRailProps {
  accounts: AccountView[];
  selectedList: ChatList;
  folders: ChatFolderInfo[];
  planeMode: PlaneMode;
  health: DualPlaneHealth;
  onSelectPlane: (mode: PlaneMode) => void;
  onOpenProxy: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function isSameList(a: ChatList, b: ChatList): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "folder" && b.kind === "folder") {
    return a.folder_id === b.folder_id;
  }
  return true;
}

export function AccountRail({
  accounts,
  selectedList,
  folders,
  planeMode,
  health,
  onSelectPlane,
  onOpenProxy,
  onDispatch,
}: AccountRailProps) {
  const [aboutOpen, setAboutOpen] = useState(false);
  const [addingAccount, setAddingAccount] = useState(false);
  const [accountName, setAccountName] = useState("");

  const handleAddAccount = async () => {
    if (!accountName.trim()) return;
    await onDispatch({ command: "add_account", display_name: accountName.trim() });
    setAccountName("");
    setAddingAccount(false);
  };

  return (
    <aside className="glass-pane account-rail" aria-label="Accounts, Folders, and Planes">
      <div className="rail-section">
        <HomiesMark size={34} />

        <div className="rail-section" role="group" aria-label="Accounts">
          {accounts.map((acc) => (
            <button
              key={acc.id}
              type="button"
              className={acc.is_active ? "rail-btn active" : "rail-btn"}
              title={`${acc.display_name} (${acc.auth_state.state})`}
              onClick={() => void onDispatch({ command: "switch_account", account_id: acc.id })}
            >
              {acc.display_name.slice(0, 6)}
            </button>
          ))}
          {addingAccount ? (
            <div className="stack" style={{ width: "100%" }}>
              <input
                className="input"
                style={{ padding: "4px 6px", fontSize: 11 }}
                placeholder="Label"
                value={accountName}
                onChange={(e) => setAccountName(e.target.value)}
              />
              <button type="button" className="rail-btn active" onClick={() => void handleAddAccount()}>
                Save
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="rail-btn"
              onClick={() => setAddingAccount(true)}
              aria-label="Add account"
            >
              + Acct
            </button>
          )}
        </div>

        <div className="rail-divider" />

        <div className="rail-section" role="tablist" aria-label="Chat Folders">
          <button
            type="button"
            role="tab"
            aria-selected={isSameList(selectedList, { kind: "main" })}
            className={isSameList(selectedList, { kind: "main" }) ? "rail-btn active" : "rail-btn"}
            onClick={() => void onDispatch({ command: "select_folder", chat_list: { kind: "main" } })}
          >
            Main
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={isSameList(selectedList, { kind: "archive" })}
            className={isSameList(selectedList, { kind: "archive" }) ? "rail-btn active" : "rail-btn"}
            onClick={() => void onDispatch({ command: "select_folder", chat_list: { kind: "archive" } })}
          >
            Archive
          </button>
          {folders.map((folder) => {
            const list: ChatList = { kind: "folder", folder_id: folder.id };
            const active = isSameList(selectedList, list);
            return (
              <button
                key={folder.id}
                type="button"
                role="tab"
                aria-selected={active}
                className={active ? "rail-btn active" : "rail-btn"}
                onClick={() => void onDispatch({ command: "select_folder", chat_list: list })}
              >
                {folder.name.slice(0, 7)}
              </button>
            );
          })}
        </div>

        <div className="rail-divider" />

        <div className="rail-section" role="group" aria-label="Plane View Mode">
          {(["telegram", "split", "hermes"] as PlaneMode[]).map((mode) => (
            <button
              key={mode}
              type="button"
              className={planeMode === mode ? "rail-btn active" : "rail-btn"}
              onClick={() => onSelectPlane(mode)}
            >
              {mode === "telegram" ? "TG" : mode === "hermes" ? "Hermes" : "Split"}
            </button>
          ))}
        </div>
      </div>

      <div className="rail-section">
        <button type="button" className="rail-btn" onClick={onOpenProxy}>
          {health.kill_switch_enabled ? "KILL ON" : health.proxy_active ? "Proxy*" : "Proxy"}
        </button>
        <button
          type="button"
          className="rail-btn"
          onClick={() => void onDispatch({ command: "lock_app" })}
        >
          Lock
        </button>
        <button
          type="button"
          className="rail-btn"
          onClick={() => setAboutOpen(true)}
        >
          About
        </button>

        <div className="health-strip" aria-label="Dual-Plane Health">
          <div
            className={`health-item ${
              health.telegram_last_error
                ? "error"
                : health.kill_switch_enabled || !health.telegram_connected
                  ? "warn"
                  : ""
            }`}
          >
            <span className="health-label">Plane A</span>
            <span className="health-value">
              {health.kill_switch_enabled ? "BLOCKED" : health.telegram_state.toUpperCase()}
            </span>
          </div>
          <div
            className={`health-item ${
              health.hermes_last_error
                ? "error"
                : health.hermes_connected_agents === 0
                  ? "warn"
                  : ""
            }`}
          >
            <span className="health-label">Plane B</span>
            <span className="health-value">
              {health.hermes_connected_agents}/{health.hermes_total_agents} LIVE
            </span>
          </div>
        </div>
      </div>

      {aboutOpen && (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label="About Homies"
          onClick={() => setAboutOpen(false)}
        >
          <div className="modal-panel" onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <h2>About Homies</h2>
              <button type="button" className="btn btn-sm" onClick={() => setAboutOpen(false)}>
                Close
              </button>
            </div>
            <p className="disclosure-banner">
              Unofficial Client Notice (Telegram API ToS 2.2): Homies is an independent desktop
              client using TDLib and is not affiliated with or endorsed by Telegram Messenger LLP.
            </p>
            <p className="muted-caption">
              Dual-Plane Telegram + Hermes Agent desktop console with zero telemetry, local
              SQLCipher/HMX1 encryption, and native OS glass chrome.
            </p>
          </div>
        </div>
      )}
    </aside>
  );
}
