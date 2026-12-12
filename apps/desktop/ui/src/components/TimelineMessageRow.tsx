import type {
  GatewayView,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import { resolveMessageSenderAvatar } from "../utils/avatars";
import { MessageBubble, type BurstPosition } from "./MessageBubble";
import { ReasoningBubble } from "./ReasoningBubble";
import { ToolEventBubble } from "./ToolEventBubble";
import { TurnFailureCard } from "./TurnFailureCard";

interface TimelineMessageRowProps {
  message: UnifiedMessage;
  conversation: UnifiedConversationSummary | null;
  gateways: GatewayView[];
  burstPosition: BurstPosition;
  reasoningOpen: boolean;
  gatewayLabel?: string;
  retryIntentId?: string | null;
  retryPromptText?: string | null;
  onToggleReasoning: (messageId: string) => void;
  onReply: (message: UnifiedMessage) => void;
  onRetrySubmission?: (intentId: string) => Promise<void>;
  onRetryAsNewTurn?: (text: string) => Promise<void>;
  onCancelQueued?: (admissionId: string) => Promise<void>;
  onRunCompact?: () => Promise<void>;
}

function classifyEventKind(
  msg: UnifiedMessage,
): "failed_turn" | "service" | "reasoning" | "tool" | "intermediate" | "message" {
  const kind = (msg.event_kind || "").toLowerCase();
  const role = (msg.role || "").toLowerCase();
  if (msg.failure || kind === "turn.failed" || kind === "failed_turn") {
    return "failed_turn";
  }
  if (
    role === "system" ||
    kind.startsWith("system.") ||
    kind.startsWith("status.") ||
    kind === "service"
  ) {
    return "service";
  }
  if (role === "reasoning" || kind === "reasoning" || kind.startsWith("thinking.") || kind === "message.reasoning") {
    return "reasoning";
  }
  if (role === "tool" || kind.startsWith("tool.") || kind === "message.tool") {
    return "tool";
  }
  if (kind.includes("intermediate") || kind === "message.progress") {
    return "intermediate";
  }
  return "message";
}

export function TimelineMessageRow({
  message,
  conversation,
  gateways,
  burstPosition,
  reasoningOpen,
  gatewayLabel,
  retryIntentId,
  retryPromptText,
  onToggleReasoning,
  onReply,
  onRetrySubmission,
  onRetryAsNewTurn,
  onCancelQueued,
  onRunCompact,
}: TimelineMessageRowProps) {
  const surfaceKind = classifyEventKind(message);
  const isGroup = conversation?.kind === "group";

  if (surfaceKind === "failed_turn") {
    const failure = message.failure ?? {
      failure_reason: message.text || null,
      partial: message.tool_events.length > 0,
      tool_count: message.tool_events.length || null,
    };
    return (
      <div className="msg-turn-cluster">
        {message.tool_events.map((tool, idx) => (
          <ToolEventBubble
            key={tool.call_id || `${message.id}-ft-${idx}`}
            tool={tool}
            islandId={`tool-${message.id}-${tool.call_id || idx}`}
            timestamp={message.timestamp}
          />
        ))}
        <TurnFailureCard
          id={message.id}
          failure={failure}
          gatewayLabel={gatewayLabel}
          timestamp={message.timestamp}
          retryIntentId={retryIntentId}
          retryPromptText={retryPromptText}
          onRetryIntent={onRetrySubmission}
          onRetryAsNewTurn={onRetryAsNewTurn}
          onRunCompact={onRunCompact}
        />
      </div>
    );
  }

  if (surfaceKind === "service") {
    return (
      <div className="msg-service" data-surface="service" role="status">
        <span>{message.text}</span>
      </div>
    );
  }

  if (surfaceKind === "reasoning") {
    const content = message.reasoning || message.text;
    if (!content) return null;
    return (
      <div className="msg-turn-cluster">
        <ReasoningBubble
          id={message.id}
          reasoning={content}
          open={reasoningOpen}
          onToggle={() => onToggleReasoning(message.id)}
          senderName={isGroup ? message.sender_name : undefined}
          timestamp={message.timestamp}
        />
      </div>
    );
  }

  if (surfaceKind === "tool") {
    const events =
      message.tool_events.length > 0
        ? message.tool_events
        : [
            {
              call_id: `tool-${message.id}`,
              name: message.sender_name || "tool",
              arguments: message.text,
              is_error: false,
              completed: true,
            },
          ];
    return (
      <div className="msg-turn-cluster">
        {events.map((tool, idx) => (
          <ToolEventBubble
            key={tool.call_id || `${message.id}-${idx}`}
            tool={tool}
            islandId={`tool-${message.id}-${tool.call_id || idx}`}
            timestamp={message.timestamp}
          />
        ))}
      </div>
    );
  }

  const hasReasoning = Boolean(message.reasoning && message.reasoning.trim().length > 0);
  const hasTools = message.tool_events.length > 0;
  const hasText = message.text.trim().length > 0;
  const senderAvatar = resolveMessageSenderAvatar(message, conversation, gateways);

  return (
    <div className={message.is_outgoing ? "msg-turn-cluster outgoing" : "msg-turn-cluster"}>
      {hasReasoning && (
        <ReasoningBubble
          id={message.id}
          reasoning={message.reasoning!}
          open={reasoningOpen}
          onToggle={() => onToggleReasoning(message.id)}
          senderName={isGroup ? message.sender_name : undefined}
          timestamp={message.timestamp}
        />
      )}

      {hasTools &&
        message.tool_events.map((tool, idx) => (
          <ToolEventBubble
            key={tool.call_id || `${message.id}-t-${idx}`}
            tool={tool}
            islandId={`tool-${message.id}-${tool.call_id || idx}`}
            timestamp={message.timestamp}
          />
        ))}

      {(hasText || (!hasReasoning && !hasTools)) && (
        <MessageBubble
          message={message}
          isGroup={isGroup}
          burstPosition={burstPosition}
          avatarSrc={senderAvatar.src}
          avatarSeed={senderAvatar.seed}
          showAvatar={isGroup && message.role !== "user" && message.sender_name !== "You"}
          isIntermediate={surfaceKind === "intermediate"}
          onReply={onReply}
          onRetrySubmission={onRetrySubmission}
          onCancelQueued={onCancelQueued}
        />
      )}
    </div>
  );
}
