import type {
  CoreCommand,
  GatewayView,
  SubagentInfo,
  UnifiedConversationSummary,
  WaitingItemView,
} from "../types/core";
import { DirectInspectorPanel } from "./DirectInspectorPanel";
import { GroupInfoPanel } from "./GroupInfoPanel";
import { IconClose } from "./Icons";

interface InspectorPaneProps {
  conversation: UnifiedConversationSummary | null;
  gateways: GatewayView[];
  subagents: SubagentInfo[];
  subagentTail: { gatewayId: string; subagentId: string; tail: unknown } | null;
  waitingItems: WaitingItemView[];
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function InspectorPane({
  conversation,
  gateways,
  subagents,
  subagentTail,
  waitingItems,
  onClose,
  onDispatch,
}: InspectorPaneProps) {
  if (!conversation) return null;

  const gateway = gateways.find((g) => g.gateway_id === conversation.gateway_id) ?? null;

  return (
    <aside
      className="pane-console"
      aria-label="Conversation Inspector"
      data-glass-island="inspector"
      data-glass-layer="1"
      data-glass-variant="inspector"
    >
      <header className="pane-header">
        <div className="stack" style={{ gap: 1 }}>
          <h2 className="pane-title">
            {conversation.kind === "group" ? "Group Info" : "Session Info"}
          </h2>
          <span className="meta-text">
            {waitingItems.length} pending across fleet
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

      {conversation.kind === "group" ? (
        <GroupInfoPanel
          conversation={conversation}
          gateways={gateways}
          onDispatch={onDispatch}
        />
      ) : (
        <DirectInspectorPanel
          conversation={conversation}
          gateway={gateway}
          subagents={subagents}
          subagentTail={subagentTail}
          onDispatch={onDispatch}
        />
      )}
    </aside>
  );
}
