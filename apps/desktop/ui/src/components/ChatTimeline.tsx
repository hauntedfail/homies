import { Fragment, useEffect, useRef } from "react";
import type { Dispatch, DispatchWithResult } from "../state/planes";
import type { ComposerContext, LightboxMedia } from "../state/useHomiesStore";
import type {
  ChatSummary,
  DraftStreamView,
  MediaFileView,
  Message,
  SecretChat,
  SponsoredMessageView,
} from "../types/core";
import { ChatComposer } from "./ChatComposer";
import { DraftStreamCard } from "./DraftStreamCard";
import { IconHomeWindow, IconLock, IconPin, IconPopOut, IconSearch } from "./Icons";
import { InChatSearchBar } from "./InChatSearchBar";
import { MessageBubble } from "./MessageBubble";
import { SecretChatControls } from "./SecretChatControls";
import { SecretMediaIngest } from "./SecretMediaIngest";
import { SponsoredCard } from "./SponsoredCard";

interface ChatTimelineProps {
  chat: ChatSummary | null;
  messages: Message[];
  hasMoreHistory: boolean;
  oldestMessageId: number | null;
  secretChat: SecretChat | null;
  activeTopicId: number;
  draftStreams: DraftStreamView[];
  sponsoredMessages: SponsoredMessageView[];
  mediaFiles: Record<string, MediaFileView>;
  resolveMediaUrl: (localPath: string) => Promise<string>;
  readSecretMedia: (chatId: number, mediaId: string, mimeType: string) => Promise<string>;
  onOpenLightbox: (media: LightboxMedia) => void;
  searchOpen: boolean;
  onCloseSearch: () => void;
  onOpenSearch: () => void;
  composerContext: ComposerContext;
  onSetComposerContext: (ctx: ComposerContext) => void;
  telegramError: string | null;
  onDismissTelegramError: () => void;
  onInspectFingerprint: (secretChatId: number) => void;
  isFloatingWindow?: boolean;
  alwaysOnTop?: boolean;
  onPopOutChat?: (chatId: number, title: string) => void;
  onToggleAlwaysOnTop?: () => void;
  onFocusMainWindow?: () => void;
  onDispatch: Dispatch;
  onSubmitCommand: DispatchWithResult;
}

function headerMonogram(title: string): string {
  const words = title.trim().split(/\s+/).filter(Boolean);
  if (words.length >= 2) return `${words[0][0]}${words[1][0]}`.toUpperCase();
  return title.trim().slice(0, 2).toUpperCase() || "CH";
}

function avatarHueClass(chatId: number): string {
  return `hue-${Math.abs(chatId) % 6}`;
}

function maskSpoilersForPreview(text: string, entities: { offset: number; length: number; entity_type: { kind: string } }[]): string {
  const spoilers = entities
    .filter((e) => e.entity_type.kind === "spoiler" && e.length > 0 && e.offset >= 0 && e.offset < text.length)
    .sort((a, b) => a.offset - b.offset);
  if (spoilers.length === 0) return text;
  let out = "";
  let cursor = 0;
  for (const sp of spoilers) {
    const start = Math.max(sp.offset, cursor);
    const end = Math.min(sp.offset + sp.length, text.length);
    if (start >= end) continue;
    if (start > cursor) out += text.slice(cursor, start);
    out += "•••";
    cursor = end;
  }
  if (cursor < text.length) out += text.slice(cursor);
  return out;
}

function formatDayLabel(unixSecs: number): string {
  const d = new Date(unixSecs * 1000);
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  return `${months[d.getUTCMonth()]} ${d.getUTCDate()}`;
}

function dayKey(unixSecs: number): string {
  const d = new Date(unixSecs * 1000);
  return `${d.getUTCFullYear()}-${d.getUTCMonth()}-${d.getUTCDate()}`;
}

export function ChatTimeline({
  chat,
  messages,
  hasMoreHistory,
  oldestMessageId,
  secretChat,
  activeTopicId,
  draftStreams,
  sponsoredMessages,
  mediaFiles,
  resolveMediaUrl,
  readSecretMedia,
  onOpenLightbox,
  searchOpen,
  onCloseSearch,
  onOpenSearch,
  composerContext,
  onSetComposerContext,
  telegramError,
  onDismissTelegramError,
  onInspectFingerprint,
  isFloatingWindow = false,
  alwaysOnTop = false,
  onPopOutChat,
  onToggleAlwaysOnTop,
  onFocusMainWindow,
  onDispatch,
  onSubmitCommand,
}: ChatTimelineProps) {
  const messagesRef = useRef<HTMLDivElement | null>(null);
  const innerRef = useRef<HTMLDivElement | null>(null);
  const lastScrollKeyRef = useRef<string>("");
  const stickToBottomRef = useRef<boolean>(true);
  const lastScrollTopRef = useRef<number>(0);

  const visibleMessages = chat
    ? chat.view_as_topics && activeTopicId > 0
      ? messages.filter((m) => m.message_thread_id === activeTopicId)
      : messages
    : [];
  const lastMessageId = visibleMessages.length > 0 ? visibleMessages[visibleMessages.length - 1].id : 0;
  const scrollKey = `${chat?.id ?? "none"}:${activeTopicId}:${lastMessageId}:${visibleMessages.length}`;

  const snapToBottom = () => {
    const el = messagesRef.current;
    if (!el) return;
    el.scrollTop = el.scrollHeight;
    lastScrollTopRef.current = el.scrollTop;
  };

  useEffect(() => {
    if (!chat) return;
    if (lastScrollKeyRef.current !== scrollKey) {
      lastScrollKeyRef.current = scrollKey;
      stickToBottomRef.current = true;
      snapToBottom();
      const raf = requestAnimationFrame(snapToBottom);
      return () => cancelAnimationFrame(raf);
    }
  }, [chat, scrollKey]);

  useEffect(() => {
    const scroller = messagesRef.current;
    const inner = innerRef.current;
    if (!scroller || !inner || typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => {
      if (stickToBottomRef.current) snapToBottom();
    });
    ro.observe(scroller);
    ro.observe(inner);
    return () => ro.disconnect();
  }, [chat?.id]);

  if (!chat) {
    return (
      <section className="timeline-stage" aria-label="Chat Timeline">
        <div className="scroll-region" style={{ justifyContent: "center", alignItems: "center" }}>
          <span className="pane-subtitle">Select a conversation to begin.</span>
        </div>
      </section>
    );
  }

  const activeDrafts = draftStreams.filter(
    (d) => d.chat_id === chat.id && (!chat.view_as_topics || activeTopicId === 0 || d.forum_topic_id === activeTopicId),
  );

  const isChannel = chat.chat_type.kind === "supergroup" && chat.chat_type.is_channel;
  const secretId = chat.secret_chat_id ?? (chat.chat_type.kind === "secret" ? chat.chat_type.secret_chat_id : null);
  const secretClosed = chat.is_secret && secretChat?.state === "closed";

  return (
    <section className="timeline-stage" aria-label="Chat Timeline">
      <header className="timeline-header">
        <div className="row" style={{ gap: 10, minWidth: 0 }}>
          <div className={`chat-avatar header-sm ${avatarHueClass(chat.id)}`}>
            {headerMonogram(chat.title)}
            {chat.is_secret && (
              <span className="chat-avatar-lock" aria-hidden="true">
                <IconLock size={10} />
              </span>
            )}
          </div>
          <div className="stack" style={{ gap: 1, minWidth: 0 }}>
            <div className="row" style={{ gap: 6, minWidth: 0 }}>
              <h2 className="pane-title">{chat.title}</h2>
              {chat.is_secret && <span className="status-tag accent">[E2EE SINGLE-DEVICE]</span>}
              {isChannel && <span className="status-tag">Channel</span>}
            </div>
            <span className="meta-text">
              {chat.is_secret
                ? "End-to-end encrypted · Vaulted in memory"
                : chat.view_as_topics
                  ? `Topics${activeTopicId > 0 ? ` · #${activeTopicId}` : ""}`
                  : isChannel
                    ? "Broadcast channel"
                    : "Encrypted cloud chat"}
            </span>
          </div>
        </div>

        <div className="row" style={{ gap: 4, flexShrink: 0 }}>
          <button
            type="button"
            className={searchOpen ? "icon-btn active" : "icon-btn"}
            aria-label="Search (Ctrl+F)"
            title="Search in conversation (Ctrl+F)"
            onClick={onOpenSearch}
          >
            <IconSearch size={15} />
          </button>
          {!isFloatingWindow && onPopOutChat && (
            <button
              type="button"
              className="icon-btn"
              aria-label="Open in Floating Window"
              title="Open in Floating Window"
              onClick={() => onPopOutChat(chat.id, chat.title)}
            >
              <IconPopOut size={15} />
            </button>
          )}
          {isFloatingWindow && onToggleAlwaysOnTop && (
            <button
              type="button"
              className={alwaysOnTop ? "icon-btn active" : "icon-btn"}
              aria-label="Pin window on top"
              aria-pressed={alwaysOnTop}
              title={alwaysOnTop ? "Pinned on top" : "Keep window on top"}
              onClick={onToggleAlwaysOnTop}
            >
              <IconPin size={15} />
            </button>
          )}
          {isFloatingWindow && onFocusMainWindow && (
            <button
              type="button"
              className="icon-btn"
              aria-label="Show main window"
              title="Show main window"
              onClick={onFocusMainWindow}
            >
              <IconHomeWindow size={15} />
            </button>
          )}
        </div>
      </header>

      {chat.is_secret && secretId !== null && (
        <div className="timeline-subbar" aria-label="Secret Chat Controls">
          <span className="meta-text">Secret Chat · In-memory vault</span>
          <div className="row-wrap" style={{ gap: 6, justifyContent: "flex-end" }}>
            {!secretClosed && <SecretMediaIngest chatId={chat.id} onDispatch={onDispatch} />}
            <SecretChatControls
              key={chat.id}
              chatId={chat.id}
              secretChatId={secretId}
              ttlSeconds={chat.message_auto_delete_time}
              closed={secretClosed}
              onInspectFingerprint={onInspectFingerprint}
              onDispatch={onDispatch}
            />
          </div>
        </div>
      )}

      {telegramError && (
        <div className="banner-alert" role="alert" data-testid="plane-a-error" style={{ borderRadius: 0, borderLeft: "none", borderRight: "none", borderTop: "none" }}>
          <span>
            <strong>Plane A (Telegram):</strong> {telegramError}
          </span>
          <button type="button" className="btn btn-ghost" onClick={onDismissTelegramError}>
            Dismiss
          </button>
        </div>
      )}

      <InChatSearchBar
        open={searchOpen}
        chatId={chat.id}
        messageThreadId={activeTopicId}
        onClose={onCloseSearch}
        onDispatch={onDispatch}
      />

      {isChannel &&
        sponsoredMessages.map((item) => (
          <SponsoredCard key={item.message.message_id} item={item} onDispatch={onDispatch} />
        ))}

      <div
        ref={messagesRef}
        className="timeline-messages"
        aria-label="Message history"
        onWheel={(e) => {
          if (e.deltaY < 0) stickToBottomRef.current = false;
        }}
        onScroll={(e) => {
          const el = e.currentTarget;
          const distFromBottom = el.scrollHeight - el.clientHeight - el.scrollTop;
          if (distFromBottom < 48) {
            stickToBottomRef.current = true;
          }
          lastScrollTopRef.current = el.scrollTop;
        }}
      >
        <div ref={innerRef} className="timeline-messages-inner">
          {hasMoreHistory && oldestMessageId !== null && (
            <button
              type="button"
              className="btn load-older-btn"
              onClick={() =>
                void onDispatch({
                  command: "load_more_history",
                  chat_id: chat.id,
                  from_message_id: oldestMessageId,
                  limit: 50,
                })
              }
            >
              Load Older History
            </button>
          )}

          {visibleMessages.map((msg, idx) => {
            const prevMsg = idx > 0 ? visibleMessages[idx - 1] : null;
            const showDayDivider = !prevMsg || dayKey(prevMsg.date) !== dayKey(msg.date);
            const replySource = msg.reply_to_message_id
              ? messages.find((m) => m.id === msg.reply_to_message_id) ?? null
              : null;
            const replyAuthor = replySource
              ? replySource.is_outgoing
                ? "You"
                : chat.title
              : msg.reply_to_message_id
                ? "Quoted Message"
                : null;
            const rawPreview =
              replySource?.content.kind === "text"
                ? maskSpoilersForPreview(replySource.content.text.text, replySource.content.text.entities)
                : null;
            const replyPreview =
              rawPreview !== null
                ? rawPreview.length > 68
                  ? `${rawPreview.slice(0, 68).trimEnd()}…`
                  : rawPreview
                : msg.reply_to_message_id
                  ? `Message #${msg.reply_to_message_id}`
                  : null;

            return (
              <Fragment key={msg.id}>
                {showDayDivider && (
                  <div className="timeline-date-pill">{formatDayLabel(msg.date)}</div>
                )}
                <MessageBubble
                  message={msg}
                  isSecretChat={chat.is_secret}
                  replyAuthor={replyAuthor}
                  replyPreview={replyPreview}
                  mediaFiles={mediaFiles}
                  resolveMediaUrl={resolveMediaUrl}
                  readSecretMedia={readSecretMedia}
                  onOpenLightbox={onOpenLightbox}
                  onReply={(m) => onSetComposerContext({ replyTo: m, editTarget: null })}
                  onEdit={(m) => onSetComposerContext({ replyTo: null, editTarget: m })}
                  onDispatch={onDispatch}
                />
              </Fragment>
            );
          })}

          {activeDrafts.map((draft) => (
            <DraftStreamCard key={`${draft.chat_id}-${draft.draft_id}`} draft={draft} />
          ))}
        </div>
      </div>

      {secretClosed ? (
        <div className="composer-bar">
          <div className="banner-alert banner-warn" role="status" data-testid="secret-closed-notice">
            <span>
              This Secret Chat is closed. Its vaulted media was shredded and no further messages
              can be sent.
            </span>
          </div>
        </div>
      ) : (
        <ChatComposer
          key={chat.id}
          chatId={chat.id}
          messageThreadId={activeTopicId}
          isSecretChat={chat.is_secret}
          context={composerContext}
          onClearContext={() => onSetComposerContext({})}
          onDispatch={onDispatch}
          onSubmitCommand={onSubmitCommand}
        />
      )}
    </section>
  );
}
