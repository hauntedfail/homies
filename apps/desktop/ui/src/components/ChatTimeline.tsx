import { useEffect, useRef, useState } from "react";
import type {
  CoreCommand,
  ToolEventView,
  UnifiedConversationSummary,
  UnifiedMessage,
  WaitingItemView,
} from "../types/core";
import { ChatComposer } from "./ChatComposer";
import {
  IconHomeWindow,
  IconInfo,
  IconPanelRight,
  IconPin,
  IconPopOut,
  IconSearch,
  IconShield,
} from "./Icons";
import { InChatSearchBar } from "./InChatSearchBar";
import { MessageBubble } from "./MessageBubble";

interface ChatTimelineProps {
  conversation: UnifiedConversationSummary | null;
  messages: UnifiedMessage[];
  hasMoreHistory: boolean;
  streamingThinking: string;
  streamingText: string;
  toolEvents: ToolEventView[];
  waitingItems: WaitingItemView[];
  replyTarget: UnifiedMessage | null;
  onSetReplyTarget: (msg: UnifiedMessage | null) => void;
  searchOpen: boolean;
  paletteOpen?: boolean;
  modalOpen?: boolean;
  onOpenSearch: () => void;
  onCloseSearch: () => void;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  bannerError: string | null;
  onDismissError: () => void;
  isFloatingWindow?: boolean;
  alwaysOnTop?: boolean;
  onToggleAlwaysOnTop?: () => void;
  onFocusMainWindow?: () => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function ChatTimeline({
  conversation,
  messages,
  hasMoreHistory,
  streamingThinking,
  streamingText,
  toolEvents,
  waitingItems,
  replyTarget,
  onSetReplyTarget,
  searchOpen,
  paletteOpen = false,
  modalOpen = false,
  onOpenSearch,
  onCloseSearch,
  inspectorOpen,
  onToggleInspector,
  bannerError,
  onDismissError,
  isFloatingWindow = false,
  alwaysOnTop = false,
  onToggleAlwaysOnTop,
  onFocusMainWindow,
  onPopOutChat,
  onDispatch,
}: ChatTimelineProps) {
  const [searchQuery, setSearchQuery] = useState("");
  const [clarifyInputs, setClarifyInputs] = useState<Record<string, string>>({});
  const scrollRef = useRef<HTMLDivElement>(null);
  const stickToBottomRef = useRef(true);

  const visibleMessages = searchOpen && searchQuery.trim()
    ? messages.filter(
        (m) =>
          m.text.toLowerCase().includes(searchQuery.trim().toLowerCase()) ||
          m.sender_name.toLowerCase().includes(searchQuery.trim().toLowerCase()),
      )
    : messages;

  useEffect(() => {
    stickToBottomRef.current = true;
  }, [conversation?.id]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !stickToBottomRef.current) return;
    el.scrollTop = el.scrollHeight;
  }, [conversation?.id, visibleMessages.length, streamingText, streamingThinking]);

  const handleScroll = () => {
    const el = scrollRef.current;
    if (!el) return;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    stickToBottomRef.current = distanceFromBottom < 80;
  };

  const convWaiting = conversation
    ? waitingItems.filter(
        (w) =>
          w.conversation_id === conversation.id ||
          (conversation.room_id && w.room_id === conversation.room_id),
      )
    : [];

  return (
    <section
      className="timeline-stage"
      role="region"
      aria-label="Chat Timeline"
      data-glass-island="stage"
      data-glass-variant="stage"
    >
      <header className="timeline-header">
        <div className="stack" style={{ gap: 2, minWidth: 0 }}>
          <div className="row" style={{ gap: 8 }}>
            <h1 className="pane-title">
              {conversation ? conversation.title : "Homies Conduit Console"}
            </h1>
            {conversation?.transport === "host_rpc" && (
              <span className="status-tag ok">HOST RPC</span>
            )}
            {conversation?.transport === "member_copy" && (
              <span className="status-tag accent">BRIDGE COPY</span>
            )}
          </div>
          {conversation && (
            <span className="meta-text">
              {conversation.kind === "group"
                ? `${conversation.member_count} members across ${conversation.gateway_labels.join(" + ")}`
                : `${conversation.gateway_labels[0] ?? conversation.gateway_id} · ${conversation.profile ?? "default"}`}
            </span>
          )}
        </div>

        <div className="row" style={{ gap: 4 }}>
          {conversation && (
            <>
              <button
                type="button"
                className="icon-btn"
                title={conversation.is_pinned ? "Unpin conversation" : "Pin conversation"}
                aria-label="Pin conversation"
                onClick={() =>
                  void onDispatch({
                    command: "toggle_pin_conversation",
                    conversation_id: conversation.id,
                    is_pinned: !conversation.is_pinned,
                  })
                }
              >
                <IconPin size={15} />
              </button>
              <button
                type="button"
                className={searchOpen ? "icon-btn active" : "icon-btn"}
                title="Search in conversation (Cmd+F)"
                aria-label="Search in conversation"
                onClick={searchOpen ? onCloseSearch : onOpenSearch}
              >
                <IconSearch size={15} />
              </button>
              {!isFloatingWindow && onPopOutChat && (
                <button
                  type="button"
                  className="icon-btn"
                  title="Pop out floating window"
                  aria-label="Pop out window"
                  onClick={() => onPopOutChat(conversation.id, conversation.title)}
                >
                  <IconPopOut size={15} />
                </button>
              )}
              {!isFloatingWindow && (
                <button
                  type="button"
                  className={inspectorOpen ? "icon-btn active" : "icon-btn"}
                  title="Toggle inspector"
                  aria-label="Toggle inspector"
                  onClick={onToggleInspector}
                >
                  <IconPanelRight size={15} />
                </button>
              )}
            </>
          )}

          {isFloatingWindow && (
            <>
              {onToggleAlwaysOnTop && (
                <button
                  type="button"
                  className={alwaysOnTop ? "btn btn-accent" : "btn"}
                  onClick={onToggleAlwaysOnTop}
                >
                  {alwaysOnTop ? "Pinned Top" : "Pin Top"}
                </button>
              )}
              {onFocusMainWindow && (
                <button
                  type="button"
                  className="icon-btn"
                  title="Focus main window"
                  aria-label="Focus main window"
                  onClick={onFocusMainWindow}
                >
                  <IconHomeWindow size={15} />
                </button>
              )}
            </>
          )}
        </div>
      </header>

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

      <div className="timeline-messages" ref={scrollRef} onScroll={handleScroll}>
        <div className="timeline-messages-inner">
          {hasMoreHistory && conversation && (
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
              Load earlier messages
            </button>
          )}

          {visibleMessages.map((msg) => (
            <MessageBubble
              key={msg.id}
              message={msg}
              isGroup={conversation?.kind === "group"}
              onReply={onSetReplyTarget}
            />
          ))}

          {(streamingThinking || streamingText || toolEvents.length > 0) && (
            <div className="msg-group">
              <article className="msg-bubble" aria-label="Streaming response">
                {streamingThinking && (
                  <pre className="pre-code-block">
                    <span className="pre-code-lang">Thinking</span>
                    <code>{streamingThinking}</code>
                  </pre>
                )}
                {toolEvents.map((t) => (
                  <div key={t.call_id || t.name} className="tool-event-row">
                    <strong>{t.name}</strong>
                    <span className="tool-mono-line">{JSON.stringify(t.arguments)}</span>
                  </div>
                ))}
                {streamingText && <div className="stream-output">{streamingText}</div>}
              </article>
            </div>
          )}

          {convWaiting.map((item) => {
            const isClarify = item.kind === "clarify";
            const isDenyOpt = (opt: string) => opt === "deny" || opt === "decline";
            const orderedOptions = isClarify
              ? item.options
              : [
                  ...item.options.filter(isDenyOpt),
                  ...item.options.filter((o) => !isDenyOpt(o)),
                ];
            const firstAllowOpt = orderedOptions.find((o) => !isDenyOpt(o));

            return (
              <div key={item.id} className="approval-sheet" role="region" aria-label={item.title}>
                <div className="approval-header">
                  <div className="approval-eyebrow">
                    {isClarify ? <IconInfo size={13} /> : <IconShield size={13} />}
                    <span>
                      {item.gateway_label} · {isClarify ? "Input needed" : "Command approval"}
                    </span>
                  </div>
                  <div className="approval-title">{item.title}</div>
                  {item.detail && <div className="approval-detail">{item.detail}</div>}
                </div>

                {item.command && (
                  <pre className="approval-command">
                    <span className="approval-prompt-sigil" aria-hidden="true">$</span>
                    <code>{item.command}</code>
                  </pre>
                )}

                {isClarify && (
                  <div className="approval-clarify-row">
                    <input
                      className="input"
                      placeholder="Type custom answer or choose an option..."
                      value={clarifyInputs[item.id] ?? ""}
                      onChange={(e) =>
                        setClarifyInputs((prev) => ({ ...prev, [item.id]: e.target.value }))
                      }
                    />
                    {clarifyInputs[item.id]?.trim() && (
                      <button
                        type="button"
                        className="btn btn-accent approval-action-btn"
                        onClick={() =>
                          void onDispatch({
                            command: "respond_waiting",
                            item_id: item.id,
                            choice: "answer",
                            answer_text: clarifyInputs[item.id],
                          })
                        }
                      >
                        Submit Answer
                      </button>
                    )}
                  </div>
                )}

                <div className={isClarify ? "approval-footer clarify" : "approval-footer"}>
                  {orderedOptions.map((opt) => {
                    const btnClass = isClarify
                      ? "btn approval-choice-btn"
                      : isDenyOpt(opt)
                        ? "btn approval-action-btn approval-btn-deny"
                        : opt === firstAllowOpt
                          ? "btn btn-accent approval-action-btn"
                          : "btn approval-action-btn";
                    return (
                      <button
                        key={opt}
                        type="button"
                        className={btnClass}
                        onClick={() =>
                          void onDispatch({
                            command: "respond_waiting",
                            item_id: item.id,
                            choice: opt,
                            answer_text: clarifyInputs[item.id] || opt,
                          })
                        }
                      >
                        {opt}
                      </button>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      <ChatComposer
        conversation={conversation}
        replyTarget={replyTarget}
        overlayActive={searchOpen || paletteOpen || modalOpen}
        onClearReply={() => onSetReplyTarget(null)}
        onSend={async (text, threadId) => {
          if (!conversation) return;
          await onDispatch({
            command: "send_message",
            conversation_id: conversation.id,
            text,
            thread_id: threadId,
          });
        }}
        onStop={async () => {
          if (!conversation) return;
          await onDispatch({
            command: "stop_conversation",
            conversation_id: conversation.id,
          });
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
