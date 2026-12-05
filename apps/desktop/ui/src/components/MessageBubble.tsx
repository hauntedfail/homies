import { useState } from "react";
import type { CoreCommand, Message } from "../types/core";
import { FormattedTextView } from "./FormattedTextView";

interface MessageBubbleProps {
  message: Message;
  isSecretChat: boolean;
  replyPreview?: string | null;
  onReply: (message: Message) => void;
  onEdit: (message: Message) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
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
  replyPreview,
  onReply,
  onEdit,
  onDispatch,
}: MessageBubbleProps) {
  const [revealMediaSpoiler, setRevealMediaSpoiler] = useState(false);

  if (message.content.kind === "screenshot_taken") {
    return (
      <div className="msg-service" role="status">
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
        return (
          <div className="agent-card">
            <div className="row-between">
              <span className="badge">{c.kind.toUpperCase()} #{c.file_id}</span>
              {isSecretChat && <span className="badge badge-accent">[VAULTED]</span>}
            </div>
            {c.has_spoiler && !revealMediaSpoiler ? (
              <button type="button" className="btn" onClick={() => setRevealMediaSpoiler(true)}>
                Reveal Media Spoiler
              </button>
            ) : (
              <FormattedTextView value={c.caption} />
            )}
          </div>
        );
      case "animation":
      case "voice_note":
      case "audio":
        return (
          <div className="agent-card">
            <div className="row-between">
              <span className="badge">
                {c.kind.toUpperCase()} ({c.duration}s)
              </span>
              {isSecretChat && <span className="badge badge-accent">[VAULTED]</span>}
            </div>
            {c.kind === "audio" && <strong>{c.performer ? `${c.performer} - ${c.title}` : c.title}</strong>}
            <FormattedTextView value={c.caption} />
          </div>
        );
      case "document":
        return (
          <div className="agent-card">
            <div className="row-between">
              <strong>{c.file_name || `File #${c.file_id}`}</strong>
              {isSecretChat && <span className="badge badge-accent">[VAULTED]</span>}
            </div>
            <span className="pane-subtitle">{c.mime_type}</span>
            {c.caption.text && <FormattedTextView value={c.caption} />}
          </div>
        );
      case "sticker":
        return (
          <div className="agent-card">
            <span className="badge">STICKER {c.emoji}</span>
            <span className="pane-subtitle">
              {c.width}x{c.height}
            </span>
          </div>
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
                <span>{opt.text}</span>
                <span className="pane-subtitle">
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

  return (
    <article className={message.is_outgoing ? "msg-bubble outgoing" : "msg-bubble"}>
      {replyPreview && <div className="msg-reply-bar">Replying to: {replyPreview}</div>}

      {renderContent()}

      {message.reply_markup?.kind === "inline_keyboard" && (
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

      <div className="row-wrap">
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
            {r.emoji} {r.total_count}
          </button>
        ))}
        <button
          type="button"
          className="reaction-pill"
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
      </div>

      <div className="msg-meta">
        <span>
          {formatClock(message.date)} {message.edit_date > 0 ? "(edited)" : ""}
        </span>
        <div className="msg-actions">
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
      </div>
    </article>
  );
}
