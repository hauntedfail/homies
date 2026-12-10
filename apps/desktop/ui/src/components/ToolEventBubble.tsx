import { useState } from "react";
import type { ToolEventView } from "../types/core";
import { formatMessageTime } from "../utils/time";
import { IconTerminal } from "./ActionIcons";
import { IconChevron } from "./Icons";

interface ToolEventBubbleProps {
  tool: ToolEventView;
  islandId: string;
  streaming?: boolean;
  timestamp?: number;
}

function formatSummary(value: unknown): string {
  if (value === undefined || value === null) return "";
  if (typeof value === "string") return value;
  try {
    const json = JSON.stringify(value);
    return json.length > 88 ? `${json.slice(0, 85)}...` : json;
  } catch {
    return String(value);
  }
}

function formatPretty(value: unknown): string {
  if (value === undefined) return "";
  if (typeof value === "string") return value;
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value);
  }
}

export function ToolEventBubble({
  tool,
  islandId,
  streaming = false,
  timestamp,
}: ToolEventBubbleProps) {
  const [expanded, setExpanded] = useState(false);
  const statusLabel = tool.completed ? (tool.is_error ? "ERROR" : "DONE") : "RUNNING";
  const statusClass = tool.completed
    ? tool.is_error
      ? "status-tag danger"
      : "status-tag ok"
    : "status-tag accent";

  return (
    <section
      className={`event-surface tool-bubble${tool.is_error ? " error" : ""}${!tool.completed ? " running" : ""}${expanded ? " open" : ""}${streaming ? " streaming" : ""}`}
      data-surface="tool"
      aria-label={`Tool ${tool.name}`}
      data-glass-island={islandId}
      data-glass-layer="2"
      data-glass-variant="card"
    >
      <button
        type="button"
        className="event-surface-toggle"
        aria-expanded={expanded}
        onClick={() => setExpanded((v) => !v)}
      >
        <span className="event-surface-head">
          <IconChevron size={13} open={expanded} />
          <IconTerminal size={13} />
          <strong className="tool-bubble-name">{tool.name}</strong>
          <span className="tool-mono-line">{formatSummary(tool.arguments)}</span>
          {timestamp ? (
            <span className="event-surface-time">{formatMessageTime(timestamp)}</span>
          ) : null}
        </span>
        <span className={statusClass}>{statusLabel}</span>
      </button>

      {expanded && (
        <div className="tool-bubble-details">
          <div className="tool-detail-section">
            <span className="tool-detail-label">Arguments</span>
            <pre className="tool-detail-pre">
              <code>{formatPretty(tool.arguments)}</code>
            </pre>
          </div>
          {tool.output !== undefined && (
            <div className="tool-detail-section">
              <span className="tool-detail-label">Output</span>
              <pre className="tool-detail-pre">
                <code>{formatPretty(tool.output)}</code>
              </pre>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
