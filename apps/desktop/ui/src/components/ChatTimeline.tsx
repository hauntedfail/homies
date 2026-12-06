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
import { IconLock, IconSearch } from "./Icons";
import { InChatSearchBar } from "./InChatSearchBar";
import { MessageBubble } from "./MessageBubble";
import { SecretChatControls } from "./SecretChatControls";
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
  onDispatch: Dispatch;
  onSubmitCommand: DispatchWithResult;
}

function headerMonogram(title: string): string {
  const words = title.trim().split(/\s+/).filter(Boolean);
  if (words.length >= 2) return `${words[0][0]}${words[1][0]}`.toUpperCase();
  return title.trim().slice(0, 2).toUpperCase() || "CH";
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
  onDispatch,
  onSubmitCommand,
}: ChatTimelineProps) {
  if (!chat) {
    return (
      <section className="timeline-stage" aria-label="Chat Timeline">
        <div className="scroll-region" style={{ justifyContent: "center", alignItems: "center" }}>
          <span className="pane-subtitle">Select a conversation to begin.</span>
        </div>
      </section>
    );
  }

  const visibleMessages =
    chat.view_as_topics && activeTopicId > 0
      ? messages.filter((m) => m.message_thread_id === activeTopicId)
      : messages;

  const activeDrafts = draftStreams.filter(
    (d) => d.chat_id === chat.id && (!chat.view_as_topics || activeTopicId === 0 || d.forum_topic_id === activeTopicId),
  );

  const isChannel = chat.chat_type.kind === "supergroup" && chat.chat_type.is_channel;
  const secretId = chat.secret_chat_id ?? (chat.chat_type.kind === "secret" ? chat.chat_type.secret_chat_id : null);
  const secretClosed = chat.is_secret && secretChat?.state === "closed";

  return (
    <section className="timeline-stage" aria-label="Chat Timeline">
      <div className="floating-header-stack">
        <header className="floating-header">
          <div className="row" style={{ gap: 11, minWidth: 0 }}>
            <div className={chat.is_secret ? "chat-avatar secret" : "chat-avatar"}>
              {chat.is_secret ? <IconLock size={15} /> : headerMonogram(chat.title)}
            </div>
            <div className="stack" style={{ gap: 2, minWidth: 0 }}>
              <div className="row-wrap" style={{ gap: 6 }}>
                <h2 className="pane-title">{chat.title}</h2>
                {chat.is_secret && <span className="pill-micro pill-accent">[E2EE SINGLE-DEVICE]</span>}
                {isChannel && <span className="pill-micro">Channel</span>}
              </div>
              <span className="pane-subtitle">
                {chat.is_secret
                  ? "E2EE · Vaulted in-memory"
                  : chat.view_as_topics
                    ? `Topics${activeTopicId > 0 ? ` · #${activeTopicId}` : ""}`
                    : isChannel
                      ? "Broadcast channel"
                      : "Encrypted cloud chat"}
              </span>
            </div>
          </div>

          <div className="row-wrap" style={{ justifyContent: "flex-end" }}>
            {chat.is_secret && secretId !== null && (
              <SecretChatControls
                key={chat.id}
                chatId={chat.id}
                secretChatId={secretId}
                ttlSeconds={chat.message_auto_delete_time}
                closed={secretClosed}
                onInspectFingerprint={onInspectFingerprint}
                onDispatch={onDispatch}
              />
            )}
            <button
              type="button"
              className="icon-circle-btn"
              aria-label="Search (Ctrl+F)"
              title="Search in conversation (Ctrl+F)"
              onClick={onOpenSearch}
            >
              <IconSearch size={15} />
            </button>
          </div>
        </header>

        {telegramError && (
          <div className="banner-alert" role="alert" data-testid="plane-a-error">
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
      </div>

      <div
        className={
          chat.is_secret
            ? "scroll-region timeline-messages secret-timeline"
            : "scroll-region timeline-messages"
        }
        aria-label="Message history"
      >
        {isChannel &&
          sponsoredMessages.map((item) => (
            <SponsoredCard key={item.message.message_id} item={item} onDispatch={onDispatch} />
          ))}
        {hasMoreHistory && oldestMessageId !== null && (
          <button
            type="button"
            className="glass-pill-btn"
            style={{ alignSelf: "center" }}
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

        {visibleMessages.map((msg) => {
          const replySource = msg.reply_to_message_id
            ? messages.find((m) => m.id === msg.reply_to_message_id)
            : null;
          const replyPreview =
            replySource?.content.kind === "text"
              ? replySource.content.text.text.length > 68
                ? `${replySource.content.text.text.slice(0, 68).trimEnd()}…`
                : replySource.content.text.text
              : msg.reply_to_message_id
                ? `Message #${msg.reply_to_message_id}`
                : null;

          return (
            <MessageBubble
              key={msg.id}
              message={msg}
              isSecretChat={chat.is_secret}
              replyPreview={replyPreview}
              mediaFiles={mediaFiles}
              resolveMediaUrl={resolveMediaUrl}
              readSecretMedia={readSecretMedia}
              onOpenLightbox={onOpenLightbox}
              onReply={(m) => onSetComposerContext({ replyTo: m, editTarget: null })}
              onEdit={(m) => onSetComposerContext({ replyTo: null, editTarget: m })}
              onDispatch={onDispatch}
            />
          );
        })}

        {activeDrafts.map((draft) => (
          <DraftStreamCard key={`${draft.chat_id}-${draft.draft_id}`} draft={draft} />
        ))}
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
