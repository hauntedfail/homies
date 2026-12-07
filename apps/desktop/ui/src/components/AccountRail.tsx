import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import type {
  AccountView,
  ChatFolderInfo,
  ChatList,
  CoreCommand,
  DualPlaneHealth,
  PlaneMode,
} from "../types/core";
import { HomiesMark } from "./HomiesMark";
import {
  IconArchive,
  IconChats,
  IconClose,
  IconFolder,
  IconInfo,
  IconLock,
  IconMoon,
  IconShield,
  IconSun,
} from "./Icons";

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

function accountInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.trim().slice(0, 2).toUpperCase() || "AC";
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
  const [healthOpen, setHealthOpen] = useState(false);
  const [addingAccount, setAddingAccount] = useState(false);
  const [accountName, setAccountName] = useState("");
  const [theme, setTheme] = useState<"light" | "dark">(() =>
    document.documentElement.dataset.theme === "dark" ? "dark" : "light",
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem("homies-theme", theme);
    } catch {
      // Storage can be unavailable in restricted webviews; the in-memory theme still applies.
    }
  }, [theme]);

  const handleAddAccount = async () => {
    if (!accountName.trim()) return;
    await onDispatch({ command: "add_account", display_name: accountName.trim() });
    setAccountName("");
    setAddingAccount(false);
  };

  const planeAState = health.kill_switch_enabled ? "BLOCKED" : health.telegram_state.toUpperCase();
  const planeASeverity = health.telegram_last_error
    ? "error"
    : health.kill_switch_enabled || !health.telegram_connected
      ? "warn"
      : "";
  const planeBState = `${health.hermes_connected_agents}/${health.hermes_total_agents} LIVE`;
  const planeBSeverity = health.hermes_last_error
    ? "error"
    : health.hermes_connected_agents === 0
      ? "warn"
      : "";

  return (
    <aside className="pane-rail" aria-label="Accounts, Folders, and Planes">
      <div className="rail-group">
        <div className="rail-brand">
          <HomiesMark size={28} />
        </div>

        <div className="rail-group" role="group" aria-label="Accounts">
          {accounts.map((acc) => (
            <button
              key={acc.id}
              type="button"
              className={acc.is_active ? "rail-avatar-btn active" : "rail-avatar-btn"}
              title={`${acc.display_name} (${acc.auth_state.state})`}
              aria-label={acc.display_name}
              onClick={() => void onDispatch({ command: "switch_account", account_id: acc.id })}
            >
              {accountInitials(acc.display_name)}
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
              <button type="button" className="rail-folder-btn active" onClick={() => void handleAddAccount()}>
                Save
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="rail-avatar-btn"
              onClick={() => setAddingAccount(true)}
              aria-label="Add account"
              title="Add account"
            >
              +
            </button>
          )}
        </div>

        <div className="rail-divider" />

        <div className="rail-group" role="tablist" aria-label="Chat Folders">
          <button
            type="button"
            role="tab"
            aria-selected={isSameList(selectedList, { kind: "main" })}
            className={isSameList(selectedList, { kind: "main" }) ? "rail-folder-btn active" : "rail-folder-btn"}
            onClick={() => void onDispatch({ command: "select_folder", chat_list: { kind: "main" } })}
          >
            <IconChats size={16} />
            <span>Main</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={isSameList(selectedList, { kind: "archive" })}
            className={isSameList(selectedList, { kind: "archive" }) ? "rail-folder-btn active" : "rail-folder-btn"}
            onClick={() => void onDispatch({ command: "select_folder", chat_list: { kind: "archive" } })}
          >
            <IconArchive size={16} />
            <span>Archive</span>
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
                className={active ? "rail-folder-btn active" : "rail-folder-btn"}
                title={folder.name}
                onClick={() => void onDispatch({ command: "select_folder", chat_list: list })}
              >
                <IconFolder size={16} />
                <span>{folder.name.slice(0, 7)}</span>
              </button>
            );
          })}
        </div>

        <div className="rail-divider" />

        <div className="rail-mode-group" role="group" aria-label="Plane View Mode">
          {(["telegram", "split", "hermes"] as PlaneMode[]).map((mode) => (
            <button
              key={mode}
              type="button"
              className={planeMode === mode ? "rail-mode-btn active" : "rail-mode-btn"}
              onClick={() => onSelectPlane(mode)}
            >
              {mode === "telegram" ? "TG" : mode === "hermes" ? "Hermes" : "Split"}
            </button>
          ))}
        </div>
      </div>

      <div className="rail-group">
        <button
          type="button"
          className="rail-icon-btn"
          onClick={() => setTheme((current) => (current === "light" ? "dark" : "light"))}
          aria-label={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
          title={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
        >
          {theme === "light" ? <IconMoon size={16} /> : <IconSun size={16} />}
        </button>
        <button
          type="button"
          className={health.kill_switch_enabled ? "rail-icon-btn warn" : "rail-icon-btn"}
          onClick={onOpenProxy}
          aria-label={health.kill_switch_enabled ? "Proxy (Kill-Switch ON)" : "Proxy"}
          title={health.kill_switch_enabled ? "Kill-Switch ON" : health.proxy_active ? "Proxy Active" : "Proxy & Kill-Switch"}
        >
          <IconShield size={16} />
        </button>
        <button
          type="button"
          className="rail-icon-btn"
          onClick={() => void onDispatch({ command: "lock_app" })}
          aria-label="Lock"
          title="Lock App & Wipe Vault"
        >
          <IconLock size={15} />
        </button>
        <button
          type="button"
          className="rail-icon-btn"
          onClick={() => setAboutOpen(true)}
          aria-label="About"
          title="About Homies"
        >
          <IconInfo size={16} />
        </button>

        <button
          type="button"
          className="rail-health-trigger"
          aria-label="Dual-Plane Health"
          aria-expanded={healthOpen}
          title={`Plane A: ${planeAState} · Plane B: ${planeBState}`}
          onClick={() => setHealthOpen((v) => !v)}
        >
          <span className="rail-health-bars" aria-hidden="true">
            <span className={`health-bar-seg ${planeASeverity}`} />
            <span className={`health-bar-seg ${planeBSeverity}`} />
          </span>
          <span>{health.hermes_connected_agents}/{health.hermes_total_agents}</span>
          <span className="sr-only">
            Plane A {planeAState} Plane B {planeBState}
          </span>
        </button>
      </div>

      {healthOpen &&
        createPortal(
          <div className="health-popover" role="dialog" aria-label="Dual-Plane Connection Status">
            <div className="row-between">
              <strong style={{ fontSize: 12.5 }}>Connection Status</strong>
              <button
                type="button"
                className="icon-btn"
                style={{ width: 24, height: 24 }}
                aria-label="Close status"
                onClick={() => setHealthOpen(false)}
              >
                <IconClose size={13} />
              </button>
            </div>
            <div className="health-popover-row">
              <span className="pane-subtitle">Plane A (Telegram)</span>
              <span className={`status-tag ${planeASeverity === "error" ? "danger" : planeASeverity === "warn" ? "warn" : "ok"}`}>
                {planeAState}
              </span>
            </div>
            <div className="health-popover-row">
              <span className="pane-subtitle">Plane B (Hermes)</span>
              <span className={`status-tag ${planeBSeverity === "error" ? "danger" : planeBSeverity === "warn" ? "warn" : "ok"}`}>
                {planeBState}
              </span>
            </div>
            <div className="health-popover-row">
              <span className="pane-subtitle">Proxy Policy</span>
              <span className="status-tag">
                {health.kill_switch_enabled ? "Kill-Switch" : health.proxy_active ? "Active" : "Direct"}
              </span>
            </div>
          </div>,
          document.body,
        )}

      {aboutOpen &&
        createPortal(
          <div
            className="modal-backdrop"
            role="dialog"
            aria-modal="true"
            aria-label="About Homies"
            onClick={() => setAboutOpen(false)}
          >
            <div className="modal-card" onClick={(e) => e.stopPropagation()}>
              <div className="row-between">
                <div className="row">
                  <HomiesMark size={30} />
                  <div>
                    <h2 className="pane-title">About Homies</h2>
                    <div className="pane-subtitle">v0.1.0 · TDLib 1.8.71 · Native Desktop Chrome</div>
                  </div>
                </div>
                <button
                  type="button"
                  className="icon-btn"
                  aria-label="Close"
                  onClick={() => setAboutOpen(false)}
                >
                  <IconClose size={15} />
                </button>
              </div>
              <div className="banner-alert banner-warn" role="note">
                <span>
                  <strong>Unofficial Client Notice (Telegram API ToS 2.2):</strong> Homies is an
                  independent desktop client using TDLib and is not affiliated with or endorsed by
                  Telegram Messenger LLP.
                </span>
              </div>
              <p className="pane-subtitle" style={{ margin: 0, lineHeight: 1.55 }}>
                Dual-Plane Telegram + Hermes Agent desktop client with zero telemetry, local
                SQLCipher/HMX1 encryption, in-memory Secret Chat media decryption, and native OS
                Liquid Glass / Mica surfaces.
              </p>
            </div>
          </div>,
          document.body,
        )}
    </aside>
  );
}
