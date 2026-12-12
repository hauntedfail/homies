import { useEffect, useRef, useState } from "react";
import type {
  ComposerAttachment,
  GatewayView,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import { createClientId } from "../utils/ids";

export interface QueuedOfflinePrompt {
  intentId: string;
  text: string;
  threadId?: string;
  model?: string;
  reasoningEffort?: string;
}

interface UseComposerSubmitArgs {
  conversation: UnifiedConversationSummary | null;
  activeGateway: GatewayView | null;
  text: string;
  selectedModel: string;
  selectedEffort: string;
  replyTarget: UnifiedMessage | null;
  attachments: ComposerAttachment[];
  attachmentsAllowed: boolean;
  onSend: (
    text: string,
    threadId?: string,
    model?: string,
    reasoningEffort?: string,
    attachments?: ComposerAttachment[],
    intentId?: string,
  ) => Promise<void>;
  onClearSuccess: () => void;
}

export function useComposerSubmit({
  conversation,
  activeGateway,
  text,
  selectedModel,
  selectedEffort,
  replyTarget,
  attachments,
  attachmentsAllowed,
  onSend,
  onClearSuccess,
}: UseComposerSubmitArgs) {
  const [submitting, setSubmitting] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  const [offlineQueues, setOfflineQueues] = useState<Record<string, QueuedOfflinePrompt[]>>({});
  const inFlightRef = useRef(false);
  const flushingOfflineRef = useRef(false);
  const pendingIntentIdRef = useRef<string | null>(null);
  const onSendRef = useRef(onSend);
  onSendRef.current = onSend;

  const convId = conversation?.id ?? null;
  const offlineQueue = convId ? (offlineQueues[convId] ?? []) : [];
  const gatewayConnected = activeGateway?.connected ?? true;

  useEffect(() => {
    pendingIntentIdRef.current = null;
    setSendError(null);
  }, [convId]);

  const headOfflineItem = offlineQueue[0] ?? null;

  useEffect(() => {
    if (!convId || !gatewayConnected || !headOfflineItem || flushingOfflineRef.current) return;

    let cancelled = false;
    flushingOfflineRef.current = true;
    const item = headOfflineItem;

    void (async () => {
      try {
        await onSendRef.current(
          item.text,
          item.threadId,
          item.model,
          item.reasoningEffort,
          undefined,
          item.intentId,
        );
        if (!cancelled) {
          setOfflineQueues((prev) => ({
            ...prev,
            [convId]: (prev[convId] ?? []).filter((q) => q.intentId !== item.intentId),
          }));
        }
      } catch (err) {
        if (!cancelled) {
          setSendError(err instanceof Error ? err.message : String(err));
        }
      } finally {
        flushingOfflineRef.current = false;
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [convId, gatewayConnected, headOfflineItem]);

  const resetPendingIntent = () => {
    pendingIntentIdRef.current = null;
  };

  const clearSendError = () => {
    setSendError(null);
  };

  const submitMessage = async () => {
    if (inFlightRef.current || !conversation) return;
    const clean = text.trim();
    if (!clean && attachments.length === 0) return;

    if (attachments.length > 0 && !attachmentsAllowed) {
      const gwName = activeGateway?.display_name ?? "This gateway";
      setSendError(
        `Attachments require a local gateway or upload support. ${gwName} cannot read local disk paths.`,
      );
      return;
    }

    inFlightRef.current = true;
    setSubmitting(true);
    setSendError(null);
    const intentId = pendingIntentIdRef.current ?? createClientId();
    pendingIntentIdRef.current = intentId;

    try {
      await onSend(
        clean,
        replyTarget?.thread_id ?? undefined,
        selectedModel || undefined,
        selectedEffort || undefined,
        attachments.length > 0 ? attachments : undefined,
        intentId,
      );
      pendingIntentIdRef.current = null;
      onClearSuccess();
    } catch (err) {
      setSendError(err instanceof Error ? err.message : String(err));
    } finally {
      inFlightRef.current = false;
      setSubmitting(false);
    }
  };

  const queueOfflinePrompt = () => {
    if (!conversation || inFlightRef.current) return;
    const clean = text.trim();
    if (!clean) return;
    if (attachments.length > 0) {
      setSendError("Offline queue supports text messages only; remove attachments to queue.");
      return;
    }
    const entry: QueuedOfflinePrompt = {
      intentId: pendingIntentIdRef.current ?? createClientId(),
      text: clean,
      threadId: replyTarget?.thread_id ?? undefined,
      model: selectedModel || undefined,
      reasoningEffort: selectedEffort || undefined,
    };
    pendingIntentIdRef.current = null;
    setSendError(null);
    setOfflineQueues((prev) => ({
      ...prev,
      [conversation.id]: [...(prev[conversation.id] ?? []), entry],
    }));
    onClearSuccess();
  };

  const cancelOfflinePrompt = (intentId: string) => {
    if (!conversation) return;
    setOfflineQueues((prev) => ({
      ...prev,
      [conversation.id]: (prev[conversation.id] ?? []).filter((q) => q.intentId !== intentId),
    }));
  };

  return {
    submitting,
    sendError,
    clearSendError,
    offlineQueue,
    resetPendingIntent,
    submitMessage,
    queueOfflinePrompt,
    cancelOfflinePrompt,
  };
}
