import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import type {
  CoreCommand,
  GatewayView,
  ToolEventView,
  UnifiedConversationSummary,
  UnifiedMessage,
  WaitingItemView,
} from "../types/core";
import {
  computeBurstPosition,
  createTimelineRowActions,
  findPrecedingUserMessage,
  resolveTimelineGatewayLabel,
} from "../utils/timelineHelpers";
import { ApprovalSheet } from "./ApprovalSheet";
import { ChatComposer } from "./ChatComposer";
import { InChatSearchBar } from "./InChatSearchBar";
import { StreamingTurnCluster } from "./StreamingTurnCluster";
import { ThinkingBubbles } from "./ThinkingBubbles";
import { TimelineHeader } from "./TimelineHeader";
import { useChromeHeight } from "../hooks/useChromeHeight";
import { TimelineMessageRow } from "./TimelineMessageRow";

interface ChatTimelineProps {
  conversation: UnifiedConversationSummary | null;
  gateways?: GatewayView[];
  messages: UnifiedMessage[];
  hasMoreHistory: boolean;
  streamingThinking: string;
  streamingText: string;
  toolEvents: ToolEventView[];
  waitingItems: WaitingItemView[];
  replyTarget: UnifiedMessage | null;
  reasoningExpandedById?: Record<string, boolean>;
  onToggleReasoning?: (id: string, defaultOpen?: boolean) => void;
  onSetReplyTarget: (msg: UnifiedMessage | null) => void;
  searchOpen: boolean;
  paletteOpen?: boolean;
  modalOpen?: boolean;
  onOpenSearch: () => void;
  onCloseSearch: () => void;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  activityCount?: number;
  onOpenActivity?: () => void;
  onStartCall?: (conversation: UnifiedConversationSummary) => void;
  bannerError: string | null;
  onDismissError: () => void;
  isFloatingWindow?: boolean;
  alwaysOnTop?: boolean;
  onToggleAlwaysOnTop?: () => void;
  onFocusMainWindow?: () => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
  /** Strict dispatch that rejects on failure (used for composer send, retry, and cancel). */
  onDispatchStrict?: (command: CoreCommand) => Promise<void>;
  /** Rejects on failure, so a waiting card can show why it did not go. */
  onRespondWaiting?: (command: CoreCommand) => Promise<void>;
}

export function ChatTimeline({
  conversation,
  gateways = [],
  messages,
  hasMoreHistory,
  streamingThinking,
  streamingText,
  toolEvents,
  waitingItems,
  replyTarget,
  reasoningExpandedById = {},
  onToggleReasoning,
  onSetReplyTarget,
  searchOpen,
  paletteOpen = false,
  modalOpen = false,
  onOpenSearch,
  onCloseSearch,
  inspectorOpen,
  onToggleInspector,
  activityCount = 0,
  onOpenActivity,
  onStartCall,
  bannerError,
  onDismissError,
  isFloatingWindow = false,
  alwaysOnTop = false,
  onToggleAlwaysOnTop,
  onFocusMainWindow,
  onPopOutChat,
  onDispatch,
  onDispatchStrict,
  onRespondWaiting,
}: ChatTimelineProps) {
  const dispatchStrict = onDispatchStrict ?? onDispatch;
  const [searchQuery, setSearchQuery] = useState("");
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [localReasoningState, setLocalReasoningState] = useState<Record<string, boolean>>({});
  const scrollRef = useRef<HTMLDivElement>(null);
  const stickToBottomRef = useRef(true);
  const loadingOlderRef = useRef(false);
  const pendingAnchorRef = useRef<{
    scrollHeight: number;
    scrollTop: number;
    firstId: string | null;
  } | null>(null);
  const prevConvIdRef = useRef<string | null>(conversation?.id ?? null);

  const visibleMessages =
    searchOpen && searchQuery.trim()
      ? messages.filter(
          (m) =>
            m.text.toLowerCase().includes(searchQuery.trim().toLowerCase()) ||
            m.sender_name.toLowerCase().includes(searchQuery.trim().toLowerCase()),
        )
      : messages;

  const firstMsgId = visibleMessages[0]?.id ?? null;

  useEffect(() => {
    if (prevConvIdRef.current !== (conversation?.id ?? null)) {
      prevConvIdRef.current = conversation?.id ?? null;
      stickToBottomRef.current = true;
      loadingOlderRef.current = false;
      pendingAnchorRef.current = null;
      setLoadingOlder(false);
    }
  }, [conversation?.id]);

  useLayoutEffect(() => {
    const el = scrollRef.current;
    if (!el) return;

    const anchor = pendingAnchorRef.current;
    if (anchor && firstMsgId !== anchor.firstId) {
      const delta = el.scrollHeight - anchor.scrollHeight;
      el.scrollTop = anchor.scrollTop + Math.max(0, delta);
      pendingAnchorRef.current = null;
      loadingOlderRef.current = false;
      setLoadingOlder(false);
    } else if (stickToBottomRef.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, [conversation?.id, visibleMessages.length, firstMsgId, streamingText, streamingThinking, toolEvents.length]);

  useEffect(() => {
    if (!hasMoreHistory && loadingOlderRef.current) {
      loadingOlderRef.current = false;
      setLoadingOlder(false);
    }
  }, [hasMoreHistory]);

  const handleScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    stickToBottomRef.current = distanceFromBottom < 80;

    if (
      el.scrollTop <= 80 &&
      hasMoreHistory &&
      conversation &&
      !loadingOlderRef.current &&
      !searchOpen
    ) {
      loadingOlderRef.current = true;
      setLoadingOlder(true);
      pendingAnchorRef.current = {
        scrollHeight: el.scrollHeight,
        scrollTop: el.scrollTop,
        firstId: firstMsgId,
      };
      void onDispatch({
        command: "load_more_messages",
        conversation_id: conversation.id,
      }).finally(() => {
        loadingOlderRef.current = false;
        setLoadingOlder(false);
      });
    }
  };

  const handleToggleReasoning = (id: string, defaultOpen = false) => {
    if (onToggleReasoning) {
      onToggleReasoning(id, defaultOpen);
      return;
    }
    setLocalReasoningState((prev) => ({ ...prev, [id]: !(prev[id] ?? defaultOpen) }));
  };

  const isReasoningOpen = (id: string, defaultOpen = false): boolean => {
    if (onToggleReasoning) {
      return reasoningExpandedById[id] ?? defaultOpen;
    }
    return localReasoningState[id] ?? defaultOpen;
  };

  const convWaiting = conversation
    ? waitingItems.filter(
        (w) =>
          w.conversation_id === conversation.id ||
          (conversation.room_id && w.room_id === conversation.room_id),
      )
    : [];

  const streamReasoningKey = `stream:${conversation?.id ?? "none"}`;
  const { chromeRef, chromeHeight } = useChromeHeight<HTMLDivElement>();
  const gwLabel = resolveTimelineGatewayLabel(conversation, gateways);
  const rowActions = createTimelineRowActions(conversation, dispatchStrict);

  return (
    <section
      className="timeline-stage"
      role="region"
      aria-label="Chat Timeline"
      data-glass-island="stage"
      data-glass-layer="1"
      data-glass-variant="stage"
      style={{ "--timeline-chrome-height": `${chromeHeight}px` } as CSSProperties}
    >
      <div className="timeline-chrome" ref={chromeRef}>
        <TimelineHeader
          conversation={conversation}
          gateways={gateways}
          searchOpen={searchOpen}
          inspectorOpen={inspectorOpen}
          isFloatingWindow={isFloatingWindow}
          alwaysOnTop={alwaysOnTop}
          activityCount={activityCount}
          onOpenSearch={onOpenSearch}
          onCloseSearch={onCloseSearch}
          onToggleInspector={onToggleInspector}
          onOpenActivity={onOpenActivity}
          onStartCall={onStartCall}
          onToggleAlwaysOnTop={onToggleAlwaysOnTop}
          onFocusMainWindow={onFocusMainWindow}
          onPopOutChat={onPopOutChat}
          onDispatch={onDispatch}
        />

        {bannerError && (
          <div className="banner-alert" role="alert">
            <span>{bannerError}</span>
            <button type="button" className="btn-subtle-action" onClick={onDismissError}>
              Dismiss
            </button>
          </div>
        )}

        {conversation?.subject_mismatch_notice && (
          <div className="timeline-subbar" role="status">
            <span className="status-tag warn">SUBJECT BRIDGE</span>
            <span className="pane-subtitle" style={{ flex: 1 }}>
              {conversation.subject_mismatch_notice}
            </span>
          </div>
        )}

        {conversation?.kind === "group" && conversation.members.length > 0 && (
          <div className="timeline-subbar">
            <div className="row-wrap" style={{ gap: 6 }}>
              {conversation.members.map((m) => (
                <span key={m.member_id} className="status-tag">
                  @{m.handle}
                  {m.gateway_label ? ` · ${m.gateway_label}` : ""}
                  {m.activity_status && m.activity_status !== "idle"
                    ? ` (${m.activity_status})`
                    : ""}
                </span>
              ))}
            </div>
          </div>
        )}

        <InChatSearchBar
          open={searchOpen}
          query={searchQuery}
          matchCount={visibleMessages.length}
          onChangeQuery={setSearchQuery}
          onClose={() => {
            setSearchQuery("");
            onCloseSearch();
          }}
        />
      </div>

      <div
        className="timeline-messages"
        data-glass-clip="true"
        ref={scrollRef}
        onScroll={handleScroll}
      >
        <div className="timeline-messages-inner">
          {loadingOlder && hasMoreHistory && conversation && (
            <button
              type="button"
              className="btn load-older-btn"
              onClick={() =>
                void onDispatch({
                  command: "load_more_messages",
                  conversation_id: conversation.id,
                })
              }
            >
              Loading earlier messages...
            </button>
          )}

          {visibleMessages.map((msg, idx) => {
            const opener = msg.failure || msg.event_kind === "turn.failed"
              ? findPrecedingUserMessage(visibleMessages, idx)
              : null;
            return (
              <TimelineMessageRow
                key={msg.id}
                message={msg}
                conversation={conversation}
                gateways={gateways}
                burstPosition={computeBurstPosition(visibleMessages, idx)}
                reasoningOpen={isReasoningOpen(msg.id, false)}
                gatewayLabel={gwLabel}
                retryIntentId={opener?.submission_id ?? opener?.client_id ?? null}
                retryPromptText={opener?.text ?? null}
                onToggleReasoning={(id) => handleToggleReasoning(id, false)}
                onReply={onSetReplyTarget}
                onRetrySubmission={rowActions.onRetrySubmission}
                onRetryAsNewTurn={rowActions.onRetryAsNewTurn}
                onCancelQueued={rowActions.onCancelQueued}
                onRunCompact={rowActions.onRunCompact}
              />
            );
          })}

          <StreamingTurnCluster
            thinking={streamingThinking}
            thinkingOpen={isReasoningOpen(streamReasoningKey, true)}
            onToggleThinking={() => handleToggleReasoning(streamReasoningKey, true)}
            tools={toolEvents}
            text={streamingText}
            timestamp={Math.floor(Date.now() / 1000)}
          />

          {convWaiting.map((item) => (
            <ApprovalSheet
              key={item.id}
              item={item}
              onDispatch={onDispatch}
              onRespond={onRespondWaiting}
            />
          ))}
        </div>
      </div>

      <ThinkingBubbles
        active={Boolean(
          conversation?.working ||
            conversation?.blocked ||
            (conversation?.waiting_count ?? 0) > 0,
        )}
        label={
          conversation?.blocked
            ? "Waiting for approval"
            : (conversation?.waiting_count ?? 0) > 0
              ? "Waiting for you"
              : conversation?.live_status_label || "Thinking..."
        }
      />

      <ChatComposer
        conversation={conversation}
        gateways={gateways}
        replyTarget={replyTarget}
        overlayActive={searchOpen || paletteOpen || modalOpen}
        onClearReply={() => onSetReplyTarget(null)}
        onConfigureSession={async ({ model, provider, reasoningEffort }) => {
          if (!conversation || conversation.kind !== "direct") return;
          await onDispatch({
            command: "set_session_config",
            conversation_id: conversation.id,
            model,
            provider,
            reasoning_effort: reasoningEffort,
          });
        }}
        onSend={async (text, threadId, model, reasoningEffort, attachments, intentId) => {
          if (!conversation) return;
          await dispatchStrict({
            command: "send_message",
            conversation_id: conversation.id,
            text,
            thread_id: threadId,
            model,
            reasoning_effort: reasoningEffort,
            attachments: attachments?.map((item) => ({
              name: item.name,
              mime: item.mime,
              data_base64: item.dataBase64,
            })),
            intent_id: intentId,
          });
        }}
        onStop={async () => {
          if (!conversation) return;
          await onDispatch({
            command: "stop_conversation",
            conversation_id: conversation.id,
          });
        }}
        onReconnectGateway={async (gatewayId) => {
          await onDispatch({ command: "connect_gateway", gateway_id: gatewayId });
        }}
        onDraftChange={(draft) => {
          if (!conversation) return;
          void onDispatch({
            command: "set_conversation_draft",
            conversation_id: conversation.id,
            text: draft,
          });
        }}
      />
    </section>
  );
}
