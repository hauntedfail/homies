import { useEffect, useRef, useState } from "react";
import type { UnifiedMessage } from "../types/core";
import { IconCheck, IconChecks } from "./Icons";
import { RichMarkdown } from "./RichMarkdown";

export type BurstPosition = "single" | "first" | "middle" | "last";

interface MessageBubbleProps {
  message: UnifiedMessage;
  isGroup: boolean;
  burstPosition?: BurstPosition;
  onReply: (message: UnifiedMessage) => void;
}

function formatMessageTime(unixSecs: number): string {
  if (!unixSecs) return "";
  const d = new Date(unixSecs * 1000);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function MessageBubble({
  message,
  isGroup,
  burstPosition = "single",
  onReply,
}: MessageBubbleProps) {
  const [showReasoning, setShowReasoning] = useState(false);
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
      <div className="msg-service" role="status">
        <span>{message.text}</span>
      </div>
    );
  }

  const isOut = message.is_outgoing;
  const showSenderHeader =
    !isOut &&
    (burstPosition === "single" || burstPosition === "first") &&
    (isGroup || Boolean(message.sender_handle) || Boolean(message.sender_gateway_label));
  const showTail = burstPosition === "single" || burstPosition === "last";
  const tightBurst = burstPosition === "middle" || burstPosition === "last";
  const groupClass = `${isOut ? "msg-group outgoing" : "msg-group"}${tightBurst ? " burst-tight" : ""}`;
  const bubbleClass = `${isOut ? "msg-bubble outgoing" : "msg-bubble"} burst-${burstPosition}`;

  return (
    <div className={groupClass}>
      <article
        className={bubbleClass}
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
          </div>
        )}

        {message.reasoning && (
          <div className="stack" style={{ gap: 4 }}>
            <button
              type="button"
              className="btn-subtle-action"
              onClick={() => setShowReasoning((v) => !v)}
            >
              {showReasoning ? "Hide reasoning" : "Show reasoning"}
            </button>
            {showReasoning && <div className="thinking-box">{message.reasoning}</div>}
          </div>
        )}

        {message.tool_events.length > 0 && (
          <div className="stack" style={{ gap: 4 }}>
            {message.tool_events.map((tool) => (
              <div
                key={tool.call_id || tool.name}
                className={tool.is_error ? "tool-event-row err" : "tool-event-row"}
              >
                <div className="row-between">
                  <strong>{tool.name}</strong>
                  <span className={tool.completed ? "status-tag ok" : "status-tag accent"}>
                    {tool.completed ? (tool.is_error ? "ERROR" : "DONE") : "RUNNING"}
                  </span>
                </div>
                <span className="tool-mono-line">{JSON.stringify(tool.arguments)}</span>
              </div>
            ))}
          </div>
        )}

        <RichMarkdown text={message.text} />

        <div className="msg-footer">
          <span className="msg-meta">
            <span>{formatMessageTime(message.timestamp)}</span>
            {isOut && (
              <span className="msg-check-icon" aria-label="Delivered">
                <IconChecks size={13} />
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
    </div>
  );
}
