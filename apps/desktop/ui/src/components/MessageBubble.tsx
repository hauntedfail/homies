import { useEffect, useRef, useState } from "react";
import type { UnifiedMessage } from "../types/core";
import { formatMessageTime } from "../utils/time";
import { Avatar } from "./Avatar";
import { IconCheck, IconChecks } from "./Icons";
import { MessageAttachments } from "./MessageAttachments";
import { RichMarkdown } from "./RichMarkdown";

export type BurstPosition = "single" | "first" | "middle" | "last";

interface MessageBubbleProps {
  message: UnifiedMessage;
  isGroup: boolean;
  burstPosition?: BurstPosition;
  avatarSrc?: string | null;
  avatarSeed?: string;
  showAvatar?: boolean;
  isIntermediate?: boolean;
  onReply: (message: UnifiedMessage) => void;
}

export function MessageBubble({
  message,
  isGroup,
  burstPosition = "single",
  avatarSrc = null,
  avatarSeed,
  showAvatar = false,
  isIntermediate = false,
  onReply,
}: MessageBubbleProps) {
  const [copied, setCopied] = useState(false);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  if (message.role === "system") {
    return (
      <div className="msg-service" data-surface="service" role="status">
        <span>{message.text}</span>
        {message.timestamp ? (
          <span className="msg-service-time">{formatMessageTime(message.timestamp)}</span>
        ) : null}
      </div>
    );
  }

  const isOut = message.is_outgoing;
  const showSenderHeader =
    !isOut &&
    (isGroup ||
      ((burstPosition === "single" || burstPosition === "first") &&
        (Boolean(message.sender_handle) || Boolean(message.sender_gateway_label))));
  const showTail = burstPosition === "single" || burstPosition === "last";
  const tightBurst = burstPosition === "middle" || burstPosition === "last";
  const groupClass = `${isOut ? "msg-group outgoing" : "msg-group"}${tightBurst ? " burst-tight" : ""}`;
  const bubbleClass = `${isOut ? "msg-bubble outgoing" : "msg-bubble"} burst-${burstPosition}${isIntermediate ? " intermediate" : ""}`;

  const bubble = (
    <article
      className={bubbleClass}
      data-surface={isIntermediate ? "intermediate" : "message"}
      aria-label={`Message from ${message.sender_name}`}
      data-glass-island={`msg-${message.id}`}
      data-glass-layer="2"
      data-glass-variant={isOut ? "bubble-out" : "bubble-in"}
    >
      <div className="msg-actions" role="toolbar" aria-label="Message actions">
        <button
          type="button"
          className="msg-action-btn"
          onClick={() => onReply(message)}
        >
          Reply
        </button>
        <button
          type="button"
          className="msg-action-btn"
          onClick={() => {
            void navigator.clipboard?.writeText(message.text);
            setCopied(true);
            if (copyTimerRef.current !== null) {
              window.clearTimeout(copyTimerRef.current);
            }
            copyTimerRef.current = window.setTimeout(() => {
              setCopied(false);
              copyTimerRef.current = null;
            }, 1400);
          }}
        >
          {copied ? (
            <>
              <IconCheck size={11} />
              <span>Copied</span>
            </>
          ) : (
            "Copy"
          )}
        </button>
      </div>

      {showSenderHeader && (
        <div className="row-wrap" style={{ gap: 6 }}>
          <span className="msg-sender-name">
            {message.sender_name}
            {message.sender_handle ? ` (@${message.sender_handle})` : ""}
          </span>
          {message.sender_gateway_label && (
            <span className="status-tag accent">{message.sender_gateway_label}</span>
          )}
          {isIntermediate && <span className="status-tag">UPDATE</span>}
        </div>
      )}

      {message.attachments && message.attachments.length > 0 && (
        <MessageAttachments attachments={message.attachments} />
      )}

      <RichMarkdown text={message.text} />

      <div className="msg-footer">
        <span className="msg-meta">
          <span>{formatMessageTime(message.timestamp)}</span>
          {isOut && (
            <span
              className={
                message.delivery_status === "failed"
                  ? "msg-check-icon failed"
                  : message.delivery_status === "pending"
                    ? "msg-check-icon pending"
                    : "msg-check-icon"
              }
              aria-label={
                message.delivery_status === "failed"
                  ? "Failed to send"
                  : message.delivery_status === "pending"
                    ? "Sending"
                    : "Delivered"
              }
              title={
                message.delivery_status === "failed"
                  ? "Failed to send"
                  : message.delivery_status === "pending"
                    ? "Sending"
                    : "Delivered"
              }
            >
              {message.delivery_status === "failed" ? (
                "!"
              ) : message.delivery_status === "pending" ? (
                "…"
              ) : (
                <IconChecks size={13} />
              )}
            </span>
          )}
        </span>
      </div>

      {showTail && (
        <svg
          className={isOut ? "msg-tail outgoing" : "msg-tail incoming"}
          viewBox="0 0 11 15"
          aria-hidden="true"
        >
          <path
            d="M11 0C11 6.8 8.2 11.4 0.6 14.5C3.4 14.8 7.5 14.1 11 11.6V0Z"
            fill="currentColor"
          />
        </svg>
      )}
    </article>
  );

  if (showAvatar && !isOut) {
    return (
      <div className={groupClass}>
        <div className="msg-row-with-avatar" data-testid={`msg-row-${message.id}`}>
          <Avatar
            src={avatarSrc}
            name={message.sender_name}
            seed={avatarSeed ?? message.sender_name}
            size="sm"
            className="msg-row-avatar"
            ariaLabel={`${message.sender_name} avatar`}
          />
          {bubble}
        </div>
      </div>
    );
  }

  return <div className={groupClass}>{bubble}</div>;
}
