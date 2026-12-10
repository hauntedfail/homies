import type { CSSProperties } from "react";
import type { CoreBridge } from "../ipc/bridge";
import type {
  CoreCommand,
  GatewayView,
  InspectorTab,
  SubagentInfo,
  UnifiedConversationSummary,
  WaitingItemView,
} from "../types/core";
import { useChromeHeight } from "../hooks/useChromeHeight";
import { resolveActiveProfileName } from "../utils/identityMemory";
import { IconActivity } from "./ActionIcons";
import { ActivityPanel } from "./ActivityPanel";
import { DirectInspectorPanel } from "./DirectInspectorPanel";
import { GroupInfoPanel } from "./GroupInfoPanel";
import { IconClose, IconIdentity, IconInfo } from "./Icons";
import { IdentityPane } from "./IdentityPane";

interface InspectorPaneProps {
  conversation: UnifiedConversationSummary | null;
  conversations: UnifiedConversationSummary[];
  gateways: GatewayView[];
  subagents: SubagentInfo[];
  subagentTail: { gatewayId: string; subagentId: string; tail: unknown } | null;
  waitingItems: WaitingItemView[];
  activeTab: InspectorTab;
  onSelectTab: (tab: InspectorTab) => void;
  bridge?: CoreBridge;
  onEditPersona?: (gatewayId: string, profile: string) => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
  onDispatchStrict?: (command: CoreCommand) => Promise<void>;
}

export function InspectorPane({
  conversation,
  conversations,
  gateways,
  subagents,
  subagentTail,
  waitingItems,
  activeTab,
  onSelectTab,
  bridge,
  onEditPersona,
  onPopOutChat,
  onClose,
  onDispatch,
  onDispatchStrict,
}: InspectorPaneProps) {
  const { chromeRef, chromeHeight } = useChromeHeight<HTMLDivElement>();

  if (!conversation && activeTab !== "activity") return null;

  const gateway = conversation
    ? (gateways.find((g) => g.gateway_id === conversation.gateway_id) ?? null)
    : null;
  const workingCount = conversations.filter((c) => c.working).length;
  const activityTotal = subagents.length + workingCount;
  const isDirect = conversation?.kind === "direct";
  const effectiveTab: InspectorTab =
    !isDirect && activeTab === "identity" ? "overview" : activeTab;
  const activeProfileName = isDirect ? resolveActiveProfileName(conversation, gateway) : null;

  return (
    <aside
      className="pane-console"
      aria-label="Conversation Inspector"
      data-glass-island="inspector"
      data-glass-layer="1"
      data-glass-variant="inspector"
      style={{ "--pane-chrome-height": `${chromeHeight}px` } as CSSProperties}
    >
      <div className="pane-chrome" ref={chromeRef}>
        <header className="pane-header" data-tauri-drag-region="deep">
          <div className="stack" style={{ gap: 1 }}>
            <h2 className="pane-title">
              {effectiveTab === "activity"
                ? "Activity"
                : effectiveTab === "identity"
                  ? "Identity"
                  : conversation?.kind === "group"
                    ? "Group Info"
                    : "Session Info"}
            </h2>
            <span className="meta-text">
              {effectiveTab === "activity"
                ? `${activityTotal} active tasks`
                : effectiveTab === "identity"
                  ? `${gateway?.display_name ?? conversation?.gateway_id ?? ""}${activeProfileName ? ` · ${activeProfileName}` : ""}`
                  : `${waitingItems.length} pending across fleet`}
            </span>
          </div>
          <button
            type="button"
            className="icon-btn"
            aria-label="Close inspector"
            onClick={onClose}
          >
            <IconClose size={15} />
          </button>
        </header>

        <div className="inspector-tab-bar">
          <div className="segmented-bar" role="tablist" aria-label="Inspector views">
            <button
              type="button"
              role="tab"
              aria-selected={effectiveTab === "overview"}
              className={effectiveTab === "overview" ? "segmented-item active" : "segmented-item"}
              onClick={() => onSelectTab("overview")}
            >
              <IconInfo size={13} />
              <span>Overview</span>
            </button>
            {isDirect && (
              <button
                type="button"
                role="tab"
                aria-selected={effectiveTab === "identity"}
                className={effectiveTab === "identity" ? "segmented-item active" : "segmented-item"}
                onClick={() => onSelectTab("identity")}
              >
                <IconIdentity size={13} />
                <span>Identity</span>
              </button>
            )}
            <button
              type="button"
              role="tab"
              aria-selected={effectiveTab === "activity"}
              className={effectiveTab === "activity" ? "segmented-item active" : "segmented-item"}
              onClick={() => onSelectTab("activity")}
            >
              <IconActivity size={13} />
              <span>Activity{activityTotal > 0 ? ` (${activityTotal})` : ""}</span>
            </button>
          </div>
        </div>
      </div>

      {effectiveTab === "activity" ? (
        <ActivityPanel
          conversation={conversation}
          conversations={conversations}
          gateways={gateways}
          subagents={subagents}
          subagentTail={subagentTail}
          onPopOutChat={onPopOutChat}
          onDispatch={onDispatch}
        />
      ) : effectiveTab === "identity" && isDirect && conversation ? (
        <IdentityPane
          key={`${conversation.id}:${gateway?.gateway_id}:${activeProfileName}`}
          conversation={conversation}
          gateway={gateway}
          bridge={bridge}
          onDispatch={onDispatch}
          onDispatchStrict={onDispatchStrict}
        />
      ) : conversation?.kind === "group" ? (
        <GroupInfoPanel
          conversation={conversation}
          gateways={gateways}
          onDispatch={onDispatch}
        />
      ) : conversation ? (
        <DirectInspectorPanel
          conversation={conversation}
          gateway={gateway}
          subagents={subagents}
          subagentTail={subagentTail}
          onEditPersona={onEditPersona}
          onDispatch={onDispatch}
        />
      ) : null}
    </aside>
  );
}
