import { IconSparkles } from "./ActionIcons";
import { IconChevron } from "./Icons";
import { formatMessageTime } from "../utils/time";

interface ReasoningBubbleProps {
  id: string;
  reasoning: string;
  open: boolean;
  onToggle: () => void;
  streaming?: boolean;
  senderName?: string;
  timestamp?: number;
}

function previewSnippet(text: string): string {
  const oneLine = text.replace(/\s+/g, " ").trim();
  if (oneLine.length <= 72) return oneLine;
  return `${oneLine.slice(0, 69)}...`;
}

export function ReasoningBubble({
  id,
  reasoning,
  open,
  onToggle,
  streaming = false,
  senderName,
  timestamp,
}: ReasoningBubbleProps) {
  const title = streaming ? "Thinking · Reasoning" : "Reasoning";

  return (
    <section
      className={`event-surface reasoning-bubble${open ? " open" : ""}${streaming ? " streaming" : ""}`}
      data-surface="reasoning"
      aria-label={streaming ? "Streaming reasoning" : "Reasoning"}
      data-glass-island={`reasoning-${id}`}
      data-glass-layer="2"
      data-glass-variant="card"
    >
      <button
        type="button"
        className="event-surface-toggle"
        aria-expanded={open}
        onClick={onToggle}
      >
        <span className="event-surface-head">
          <IconChevron size={13} open={open} />
          <IconSparkles size={13} />
          <span className="event-surface-title">{title}</span>
          {senderName && <span className="meta-text">· {senderName}</span>}
          {timestamp ? (
            <span className="event-surface-time">{formatMessageTime(timestamp)}</span>
          ) : null}
        </span>
        {!open && (
          <span className="event-surface-snippet">{previewSnippet(reasoning)}</span>
        )}
      </button>

      {open && (
        <div className="reasoning-body" role="region" aria-label="Reasoning trace">
          {reasoning}
        </div>
      )}
    </section>
  );
}
