import type { LightboxMedia } from "../state/useHomiesStore";
import type { CoreCommand, MediaFileView, Message } from "../types/core";
import { FormattedTextView } from "./FormattedTextView";
import { IconChecks } from "./Icons";
import { MediaAttachmentView } from "./MediaAttachmentView";

interface MessageBubbleProps {
  message: Message;
  isSecretChat: boolean;
  replyAuthor?: string | null;
  replyPreview?: string | null;
  mediaFiles: Record<string, MediaFileView>;
  resolveMediaUrl: (localPath: string) => Promise<string>;
  readSecretMedia: (chatId: number, mediaId: string, mimeType: string) => Promise<string>;
  onOpenLightbox: (media: LightboxMedia) => void;
  onReply: (message: Message) => void;
  onEdit: (message: Message) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function displayReactionGlyph(raw: string): string {
  if (raw === "+1") return "👍";
  if (raw === "OK") return "👌";
  if (raw === "heart") return "❤️";
  return raw;
}

function formatClock(unixSecs: number): string {
  const date = new Date(unixSecs * 1000);
  const hh = String(date.getUTCHours()).padStart(2, "0");
  const mm = String(date.getUTCMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function MessageBubble({
  message,
  isSecretChat,
  replyAuthor,
  replyPreview,
  mediaFiles,
  resolveMediaUrl,
  readSecretMedia,
  onOpenLightbox,
  onReply,
  onEdit,
  onDispatch,
}: MessageBubbleProps) {
  if (message.content.kind === "screenshot_taken") {
    return (
      <div className="msg-service security-alert" role="status">
        Peer captured a screenshot in this Secret Chat
      </div>
    );
  }
  if (message.content.kind === "chat_change_title") {
    return <div className="msg-service">Chat title updated to {message.content.title}</div>;
  }
  if (message.content.kind === "forum_topic_created") {
    return <div className="msg-service">Topic created: {message.content.name}</div>;
  }
  if (message.content.kind === "forum_topic_edited") {
    return <div className="msg-service">Topic renamed: {message.content.name}</div>;
  }
  if (message.content.kind === "chat_set_message_auto_delete_time") {
    return (
      <div className="msg-service">
        Auto-delete timer set to{" "}
        {message.content.message_auto_delete_time === 0
          ? "Off"
          : `${message.content.message_auto_delete_time}s`}
      </div>
    );
  }

  const renderContent = () => {
    const c = message.content;
    switch (c.kind) {
      case "text":
        return <FormattedTextView value={c.text} />;
      case "photo":
      case "video":
      case "animation":
      case "voice_note":
      case "audio":
      case "document":
      case "sticker":
        return (
          <MediaAttachmentView
            chatId={message.chat_id}
            content={c}
            isSecretChat={isSecretChat}
            mediaFile={mediaFiles[String(c.file_id)] ?? null}
            resolveMediaUrl={resolveMediaUrl}
            readSecretMedia={readSecretMedia}
            onOpenLightbox={onOpenLightbox}
            onDispatch={onDispatch}
          />
        );
      case "poll":
        return (
          <div className="poll-box">
            <strong>{c.poll.question}</strong>
            {c.poll.options.map((opt, idx) => (
              <button
                key={idx}
                type="button"
                className={opt.is_chosen ? "poll-option-btn chosen" : "poll-option-btn"}
                disabled={c.poll.is_closed}
                onClick={() =>
                  void onDispatch({
                    command: "vote_poll",
                    chat_id: message.chat_id,
                    message_id: message.id,
                    option_ids: [idx],
                  })
                }
              >
                <span
                  className="poll-option-fill"
                  style={{ width: `${Math.max(0, Math.min(100, opt.vote_percentage))}%` }}
                  aria-hidden="true"
                />
                <span className="poll-option-label">
                  {opt.is_chosen ? "✓ " : ""}
                  {opt.text}
                </span>
                <span className="poll-option-stat">
                  {opt.voter_count} ({opt.vote_percentage}%)
                </span>
              </button>
            ))}
            <span className="pane-subtitle">
              {c.poll.total_voter_count} votes {c.poll.is_quiz ? "| Quiz" : "| Poll"}
            </span>
          </div>
        );
      case "location":
        return (
          <div className="agent-card">
            <span className="badge">LOCATION</span>
            <span className="pane-subtitle">
              {c.latitude.toFixed(4)}, {c.longitude.toFixed(4)}
            </span>
          </div>
        );
      case "rich_message":
        return (
          <div className="stack">
            {c.blocks.map((block, idx) =>
              block.kind === "divider" ? (
                <hr key={idx} style={{ borderColor: "var(--border-subtle)", width: "100%" }} />
              ) : block.kind === "preformatted" ? (
                <pre key={idx} className="pre-code-block">
                  <code>{block.text}</code>
                </pre>
              ) : "text" in block ? (
                <div key={idx}>{block.text}</div>
              ) : (
                <span key={idx} className="pane-subtitle">
                  [{block.block_type}]
                </span>
              ),
            )}
          </div>
        );
      default:
        return <span className="pane-subtitle">Unsupported message content</span>;
    }
  };

  const isSticker = message.content.kind === "sticker";
  const bubbleClass = [
    "msg-bubble",
    message.is_outgoing ? "outgoing" : "",
    isSticker ? "sticker-only" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const hasInlineKeyboard = message.reply_markup?.kind === "inline_keyboard";
  const groupClass = message.is_outgoing ? "msg-group outgoing" : "msg-group";

  return (
    <div className={groupClass}>
      <article className={bubbleClass}>
        {replyPreview && (
          <div className="msg-reply-bar">
            {replyAuthor && <span className="msg-reply-author">{replyAuthor}</span>}
            <span className="msg-reply-snippet">{replyPreview}</span>
          </div>
        )}

        {renderContent()}

        <div className="msg-actions">
          <button
            type="button"
            className="msg-action-btn"
            onClick={() =>
              void onDispatch({
                command: "toggle_reaction",
                chat_id: message.chat_id,
                message_id: message.id,
                emoji: "+1",
                add: true,
              })
            }
          >
            +React
          </button>
          <button type="button" className="msg-action-btn" onClick={() => onReply(message)}>
            Reply
          </button>
          {message.is_outgoing && message.content.kind === "text" && (
            <button type="button" className="msg-action-btn" onClick={() => onEdit(message)}>
              Edit
            </button>
          )}
          <button
            type="button"
            className="msg-action-btn"
            onClick={() =>
              void onDispatch({
                command: "pin_message",
                chat_id: message.chat_id,
                message_id: message.id,
                pin: true,
              })
            }
          >
            Pin
          </button>
          <button
            type="button"
            className="msg-action-btn"
            onClick={() =>
              void onDispatch({
                command: "forward_messages",
                chat_id: message.chat_id,
                from_chat_id: message.chat_id,
                message_ids: [message.id],
              })
            }
          >
            Forward
          </button>
          <button
            type="button"
            className="msg-action-btn"
            onClick={() =>
              void onDispatch({
                command: "delete_messages",
                chat_id: message.chat_id,
                message_ids: [message.id],
                revoke: true,
              })
            }
          >
            Delete
          </button>
        </div>

        <div className="msg-footer">
          {message.reactions.length > 0 && (
            <div className="row-wrap" style={{ gap: 4 }}>
              {message.reactions.map((r) => (
                <button
                  key={r.emoji}
                  type="button"
                  className={r.is_chosen ? "reaction-pill chosen" : "reaction-pill"}
                  onClick={() =>
                    void onDispatch({
                      command: "toggle_reaction",
                      chat_id: message.chat_id,
                      message_id: message.id,
                      emoji: r.emoji,
                      add: !r.is_chosen,
                    })
                  }
                >
                  <span>{displayReactionGlyph(r.emoji)}</span>
                  <span className="reaction-count">{r.total_count}</span>
                </button>
              ))}
            </div>
          )}

          <div className="msg-meta">
            <span>
              {message.edit_date > 0 ? "edited · " : ""}
              {formatClock(message.date)}
            </span>
            {message.is_outgoing && (
              <span className="msg-check-icon" aria-hidden="true">
                <IconChecks size={13} />
              </span>
            )}
          </div>
        </div>
      </article>

      {hasInlineKeyboard && message.reply_markup?.kind === "inline_keyboard" && (
        <div className="inline-kb-grid">
          {message.reply_markup.rows.map((row, rIdx) => (
            <div key={rIdx} className="inline-kb-row">
              {row.map((btn, bIdx) => (
                <button
                  key={bIdx}
                  type="button"
                  className="inline-kb-btn"
                  onClick={() => {
                    if (btn.kind === "callback") {
                      void onDispatch({
                        command: "click_inline_button",
                        chat_id: message.chat_id,
                        message_id: message.id,
                        payload_base64: btn.data,
                      });
                    }
                  }}
                >
                  {btn.text}
                </button>
              ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
