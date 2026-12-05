import type { Dispatch, DispatchWithResult } from "../state/planes";
import type { ComposerContext } from "../state/useHomiesStore";
import type {
  ChatSummary,
  DraftStreamView,
  Message,
  SecretChat,
  SponsoredMessageView,
} from "../types/core";
import { ChatComposer } from "./ChatComposer";
import { DraftStreamCard } from "./DraftStreamCard";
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

export function ChatTimeline({
  chat,
  messages,
  hasMoreHistory,
  oldestMessageId,
  secretChat,
  activeTopicId,
  draftStreams,
  sponsoredMessages,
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
      <section className="glass-pane" aria-label="Chat Timeline">
        <div className="scroll-region" style={{ justifyContent: "center", alignItems: "center" }}>
          <span className="pane-subtitle">Select a chat from the sidebar to start messaging.</span>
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
    <section className="glass-pane" aria-label="Chat Timeline">
      <header className="pane-header">
        <div className="stack" style={{ gap: 3 }}>
          <div className="row-wrap">
            <h2 className="pane-title">{chat.title}</h2>
            {chat.is_secret && <span className="badge badge-accent">[E2EE SINGLE-DEVICE]</span>}
            {secretChat && <span className="badge">{secretChat.state.toUpperCase()}</span>}
            {isChannel && <span className="badge">BROADCAST CHANNEL</span>}
          </div>
          <span className="pane-subtitle">
            {chat.is_secret
              ? "End-to-end encrypted on this device; media sealed in local vault"
              : chat.view_as_topics
                ? `Threaded topic view${activeTopicId > 0 ? ` | Thread #${activeTopicId}` : ""}`
                : "Telegram Cloud Chat"}
          </span>
        </div>

        <div className="row-wrap">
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
          <button type="button" className="btn" onClick={onOpenSearch}>
            Search (Ctrl+F)
          </button>
        </div>
      </header>

      {telegramError && (
        <div style={{ padding: "8px 10px 0" }}>
          <div className="banner-alert" role="alert" data-testid="plane-a-error">
            <span>
              <strong>Plane A (Telegram):</strong> {telegramError}
            </span>
            <button type="button" className="btn btn-ghost" onClick={onDismissTelegramError}>
              Dismiss
            </button>
          </div>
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

      <div className="scroll-region" aria-label="Message history">
        {hasMoreHistory && oldestMessageId !== null && (
          <button
            type="button"
            className="btn"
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
              ? replySource.content.text.text.slice(0, 72)
              : msg.reply_to_message_id
                ? `Message #${msg.reply_to_message_id}`
                : null;

          return (
            <MessageBubble
              key={msg.id}
              message={msg}
              isSecretChat={chat.is_secret}
              replyPreview={replyPreview}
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
