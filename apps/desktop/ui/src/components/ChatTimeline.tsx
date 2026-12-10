import { useState } from "react";
import type {
  CoreCommand,
  ToolEventView,
  UnifiedConversationSummary,
  UnifiedMessage,
  WaitingItemView,
} from "../types/core";
import { ChatComposer } from "./ChatComposer";
import { IconHomeWindow, IconPanelRight, IconPin, IconPopOut, IconSearch } from "./Icons";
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

  const visibleMessages = searchOpen && searchQuery.trim()
    ? messages.filter(
        (m) =>
          m.text.toLowerCase().includes(searchQuery.trim().toLowerCase()) ||
          m.sender_name.toLowerCase().includes(searchQuery.trim().toLowerCase()),
      )
    : messages;

  const convWaiting = conversation
    ? waitingItems.filter(
        (w) =>
          w.conversation_id === conversation.id ||
          (conversation.room_id && w.room_id === conversation.room_id),
      )
    : [];

  return (
    <section className="timeline-stage" role="region" aria-label="Chat Timeline">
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

      <div className="timeline-messages">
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

          {convWaiting.map((item) => (
            <div key={item.id} className="prompt-card" role="region" aria-label={item.title}>
              <div className="row-between">
                <strong>{item.title}</strong>
                <span className="status-tag warn">{item.gateway_label}</span>
              </div>
              <span className="pane-subtitle">{item.detail}</span>
              {item.command && (
                <pre className="pre-code-block">
                  <code>{item.command}</code>
                </pre>
              )}
              {item.kind === "clarify" && (
                <input
                  className="input"
                  placeholder="Type custom answer or pick an option below..."
                  value={clarifyInputs[item.id] ?? ""}
                  onChange={(e) =>
                    setClarifyInputs((prev) => ({ ...prev, [item.id]: e.target.value }))
                  }
                />
              )}
              <div className="row-wrap">
                {item.options.map((opt) => (
                  <button
                    key={opt}
                    type="button"
                    className={opt === "deny" || opt === "decline" ? "btn btn-danger" : "btn btn-accent"}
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
                ))}
                {item.kind === "clarify" && clarifyInputs[item.id]?.trim() && (
                  <button
                    type="button"
                    className="btn btn-accent"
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
            </div>
          ))}
        </div>
      </div>

      <ChatComposer
        conversation={conversation}
        replyTarget={replyTarget}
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
