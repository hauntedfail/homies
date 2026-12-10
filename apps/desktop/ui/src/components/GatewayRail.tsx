import { useEffect, useState } from "react";
import type { CoreCommand, FleetHealth, GatewayView, ScopeFilter } from "../types/core";
import { HomiesMark } from "./HomiesMark";
import {
  IconBell,
  IconChats,
  IconFolder,
  IconLock,
  IconMoon,
  IconPlus,
  IconServer,
  IconSun,
  IconUsers,
} from "./Icons";

interface GatewayRailProps {
  gateways: GatewayView[];
  scopeFilter: ScopeFilter;
  gatewayFilterId: string | null;
  health: FleetHealth;
  onSelectScope: (scope: ScopeFilter) => void;
  onSelectGatewayFilter: (gatewayId: string | null) => void;
  onOpenGateways: () => void;
  onOpenNewGroup: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function gatewayInitials(name: string): string {
  const parts = name.trim().split(/[\s-_]+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return name.trim().slice(0, 2).toUpperCase() || "GW";
}

export function GatewayRail({
  gateways,
  scopeFilter,
  gatewayFilterId,
  health,
  onSelectScope,
  onSelectGatewayFilter,
  onOpenGateways,
  onOpenNewGroup,
  onDispatch,
}: GatewayRailProps) {
  const [theme, setTheme] = useState<"light" | "dark">(() =>
    document.documentElement.dataset.theme === "dark" ? "dark" : "light",
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    try {
      window.localStorage.setItem("homies-theme", theme);
    } catch {
      // Restricted webview storage can ignore persistence.
    }
  }, [theme]);

  return (
    <aside className="pane-rail" aria-label="Gateways and Views">
      <div className="rail-group">
        <div className="rail-brand">
          <HomiesMark size={28} />
        </div>

        <button
          type="button"
          className={scopeFilter === "all" ? "rail-folder-btn active" : "rail-folder-btn"}
          onClick={() => onSelectScope("all")}
        >
          <IconFolder size={16} />
          <span>All</span>
        </button>

        <button
          type="button"
          className={scopeFilter === "direct" ? "rail-folder-btn active" : "rail-folder-btn"}
          onClick={() => onSelectScope("direct")}
        >
          <IconChats size={16} />
          <span>Chats</span>
        </button>

        <button
          type="button"
          className={scopeFilter === "groups" ? "rail-folder-btn active" : "rail-folder-btn"}
          onClick={() => onSelectScope("groups")}
        >
          <IconUsers size={16} />
          <span>Groups</span>
        </button>

        <button
          type="button"
          className={scopeFilter === "needs" ? "rail-folder-btn active" : "rail-folder-btn"}
          onClick={() => onSelectScope("needs")}
        >
          <IconBell size={16} />
          <span>Needs{health.pending_waiting > 0 ? ` (${health.pending_waiting})` : ""}</span>
        </button>

        <div className="rail-divider" role="separator" />

        <div className="rail-group" role="group" aria-label="Gateway Filters">
          {gateways.map((gw) => {
            const active = gatewayFilterId === gw.gateway_id;
            const barClass = gw.last_error
              ? "health-bar-seg error"
              : gw.connected
                ? "health-bar-seg"
                : "health-bar-seg warn";
            return (
              <button
                key={gw.gateway_id}
                type="button"
                className={active ? "rail-gw-btn active" : "rail-gw-btn"}
                title={`${gw.display_name} (${gw.connected ? "LIVE" : "OFFLINE"})`}
                aria-label={`Filter by ${gw.display_name}`}
                aria-pressed={active}
                onClick={() => onSelectGatewayFilter(active ? null : gw.gateway_id)}
              >
                <span className="rail-gw-code">{gatewayInitials(gw.display_name)}</span>
                <span className={barClass} aria-hidden="true" />
              </button>
            );
          })}
          <button
            type="button"
            className="rail-icon-btn"
            title="Manage Gateways & Links"
            aria-label="Manage Gateways"
            onClick={onOpenGateways}
          >
            <IconServer size={15} />
          </button>
          <button
            type="button"
            className="rail-icon-btn"
            title="New Multiplayer Group"
            aria-label="New Multiplayer Group"
            onClick={onOpenNewGroup}
          >
            <IconPlus size={15} />
          </button>
        </div>
      </div>

      <div className="rail-group">
        <div className="rail-health-pill" title="Connected Gateways">
          <span>
            {health.connected_gateways}/{health.total_gateways} GW
          </span>
        </div>
        <div className="row" style={{ gap: 2 }}>
          <button
            type="button"
            className="rail-icon-btn"
            title={theme === "dark" ? "Switch to Light theme" : "Switch to Dark theme"}
            aria-label={theme === "dark" ? "Switch to Light theme" : "Switch to Dark theme"}
            onClick={() => setTheme((prev) => (prev === "dark" ? "light" : "dark"))}
          >
            {theme === "dark" ? <IconSun size={15} /> : <IconMoon size={15} />}
          </button>
          <button
            type="button"
            className="rail-icon-btn"
            title="Lock Homies"
            aria-label="Lock Homies"
            onClick={() => void onDispatch({ command: "lock_app" })}
          >
            <IconLock size={15} />
          </button>
        </div>
      </div>
    </aside>
  );
}
