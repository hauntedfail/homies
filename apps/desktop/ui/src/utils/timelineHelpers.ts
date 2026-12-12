import type {
  CoreCommand,
  GatewayView,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import type { BurstPosition } from "../components/MessageBubble";
import { createClientId } from "./ids";

const BURST_WINDOW_SECS = 120;

export function computeBurstPosition(messages: UnifiedMessage[], idx: number): BurstPosition {
  const cur = messages[idx];
  if (!cur || cur.role === "system") return "single";
  const sameSender = (a: UnifiedMessage, b?: UnifiedMessage) =>
    Boolean(b) &&
    b!.role !== "system" &&
    b!.is_outgoing === a.is_outgoing &&
    b!.sender_name === a.sender_name &&
    Math.abs(b!.timestamp - a.timestamp) <= BURST_WINDOW_SECS;
  const hasPrev = idx > 0 && sameSender(cur, messages[idx - 1]);
  const hasNext = idx + 1 < messages.length && sameSender(cur, messages[idx + 1]);
  if (hasPrev && hasNext) return "middle";
  if (!hasPrev && hasNext) return "first";
  if (hasPrev && !hasNext) return "last";
  return "single";
}

export function findPrecedingUserMessage(
  messages: UnifiedMessage[],
  idx: number,
): UnifiedMessage | null {
  for (let i = idx - 1; i >= 0; i -= 1) {
    if (messages[i]?.role === "user") return messages[i];
  }
  return null;
}

export function resolveTimelineGatewayLabel(
  conversation: UnifiedConversationSummary | null,
  gateways: GatewayView[],
): string | undefined {
  if (!conversation) return undefined;
  return (
    gateways.find((g) => g.gateway_id === conversation.gateway_id)?.display_name ??
    conversation.gateway_labels[0] ??
    conversation.gateway_id
  );
}

export function createTimelineRowActions(
  conversation: UnifiedConversationSummary | null,
  dispatchStrict: (command: CoreCommand) => Promise<void>,
) {
  return {
    onRetrySubmission: async (intentId: string) => {
      if (!conversation) return;
      await dispatchStrict({
        command: "retry_submission",
        conversation_id: conversation.id,
        intent_id: intentId,
      });
    },
    onRetryAsNewTurn: async (text: string) => {
      if (!conversation) return;
      await dispatchStrict({
        command: "send_message",
        conversation_id: conversation.id,
        text,
        intent_id: createClientId(),
      });
    },
    onCancelQueued: async (admissionId: string) => {
      if (!conversation) return;
      await dispatchStrict({
        command: "cancel_queued_prompt",
        conversation_id: conversation.id,
        admission_id: admissionId,
      });
    },
    onRunCompact:
      conversation?.kind === "direct"
        ? async () => {
            await dispatchStrict({
              command: "send_message",
              conversation_id: conversation.id,
              text: "/compact",
              intent_id: createClientId(),
            });
          }
        : undefined,
  };
}
