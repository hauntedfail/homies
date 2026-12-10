import type { CSSProperties } from "react";
import type {
  CoreCommand,
  GatewayView,
  SubagentInfo,
  UnifiedConversationSummary,
  WaitingItemView,
} from "../types/core";
import { ActivityPanel } from "./ActivityPanel";
import { useChromeHeight } from "../hooks/useChromeHeight";
import { DirectInspectorPanel } from "./DirectInspectorPanel";
import { GroupInfoPanel } from "./GroupInfoPanel";
import { IconClose } from "./Icons";
import { SoulPanel } from "./SoulPanel";

interface InspectorPaneProps {
  conversation: UnifiedConversationSummary | null;
  conversations: UnifiedConversationSummary[];
  gateways: GatewayView[];
  subagents: SubagentInfo[];
  subagentTail: { gatewayId: string; subagentId: string; tail: unknown } | null;
  waitingItems: WaitingItemView[];
  activeTab: "info" | "activity" | "soul";
  onSelectTab: (tab: "info" | "activity" | "soul") => void;
  onEditPersona?: (gatewayId: string, profile: string) => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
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
  onEditPersona,
  onPopOutChat,
  onClose,
  onDispatch,
}: InspectorPaneProps) {
  const { chromeRef, chromeHeight } = useChromeHeight<HTMLDivElement>();

  if (!conversation && activeTab !== "activity") return null;

  const gateway = conversation
    ? (gateways.find((g) => g.gateway_id === conversation.gateway_id) ?? null)
    : null;
  const workingCount = conversations.filter((c) => c.working).length;
  const activityTotal = subagents.length + workingCount;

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
              {activeTab === "activity"
                ? "Activity"
                : activeTab === "soul"
                  ? "SOUL"
                  : conversation?.kind === "group"
                    ? "Group Info"
                    : "Session Info"}
            </h2>
            <span className="meta-text">
              {activeTab === "activity"
                ? `${activityTotal} active tasks`
                : activeTab === "soul"
                  ? `${conversation?.profile ?? "default"} · markdown`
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
              aria-selected={activeTab === "info"}
              className={activeTab === "info" ? "segmented-item active" : "segmented-item"}
              onClick={() => onSelectTab("info")}
            >
              Overview
            </button>
            {conversation?.kind === "direct" && (
              <button
                type="button"
                role="tab"
                aria-selected={activeTab === "soul"}
                className={activeTab === "soul" ? "segmented-item active" : "segmented-item"}
                onClick={() => onSelectTab("soul")}
              >
                SOUL
              </button>
            )}
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "activity"}
              className={activeTab === "activity" ? "segmented-item active" : "segmented-item"}
              onClick={() => onSelectTab("activity")}
            >
              Activity{activityTotal > 0 ? ` (${activityTotal})` : ""}
            </button>
          </div>
        </div>

      </div>

      {activeTab === "activity" ? (
        <ActivityPanel
          conversation={conversation}
          conversations={conversations}
          gateways={gateways}
          subagents={subagents}
          subagentTail={subagentTail}
          onPopOutChat={onPopOutChat}
          onDispatch={onDispatch}
        />
      ) : activeTab === "soul" && conversation?.kind === "direct" ? (
        <SoulPanel
          conversation={conversation}
          gateway={gateway}
          onEditPersona={onEditPersona}
          onDispatch={onDispatch}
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
