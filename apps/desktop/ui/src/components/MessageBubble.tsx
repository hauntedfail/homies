import { useEffect, useRef, useState } from "react";
import type { UnifiedMessage } from "../types/core";
import { IconCheck, IconChecks } from "./Icons";

interface MessageBubbleProps {
  message: UnifiedMessage;
  isGroup: boolean;
  onReply: (message: UnifiedMessage) => void;
}

function formatMessageTime(unixSecs: number): string {
  if (!unixSecs) return "";
  const d = new Date(unixSecs * 1000);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function MessageBubble({ message, isGroup, onReply }: MessageBubbleProps) {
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

  return (
    <div className={isOut ? "msg-group outgoing" : "msg-group"}>
      <article
        className={isOut ? "msg-bubble outgoing" : "msg-bubble"}
        aria-label={`Message from ${message.sender_name}`}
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

        {!isOut && (isGroup || message.sender_handle || message.sender_gateway_label) && (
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
            {showReasoning && (
              <pre className="pre-code-block">
                <code>{message.reasoning}</code>
              </pre>
            )}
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

        <div className="msg-body-text">{message.text}</div>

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
      </article>
    </div>
  );
}
