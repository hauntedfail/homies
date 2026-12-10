import type { ToolEventView } from "../types/core";
import { formatMessageTime } from "../utils/time";
import { ReasoningBubble } from "./ReasoningBubble";
import { RichMarkdown } from "./RichMarkdown";
import { ToolEventBubble } from "./ToolEventBubble";

interface StreamingReasoningProps {
  thinking: string;
  open: boolean;
  onToggle: () => void;
  timestamp?: number;
}

export function StreamingReasoning({
  thinking,
  open,
  onToggle,
  timestamp,
}: StreamingReasoningProps) {
  if (!thinking) return null;
  return (
    <div className="msg-turn-cluster streaming">
      <ReasoningBubble
        id="streaming"
        reasoning={thinking}
        open={open}
        onToggle={onToggle}
        streaming
        timestamp={timestamp}
      />
    </div>
  );
}

interface StreamingToolProps {
  tools: ToolEventView[];
  timestamp?: number;
}

export function StreamingTool({ tools, timestamp }: StreamingToolProps) {
  if (tools.length === 0) return null;
  return (
    <div className="msg-turn-cluster streaming">
      {tools.map((tool, idx) => (
        <ToolEventBubble
          key={tool.call_id || `${tool.name}-${idx}`}
          tool={tool}
          islandId={`stream-tool-${tool.call_id || idx}`}
          streaming
          timestamp={timestamp}
        />
      ))}
    </div>
  );
}

interface StreamingTextProps {
  text: string;
  timestamp?: number;
}

export function StreamingText({ text, timestamp }: StreamingTextProps) {
  if (!text) return null;
  return (
    <div className="msg-group">
      <article
        className="msg-bubble burst-single streaming-text-bubble"
        data-surface="streaming-text"
        aria-label="Streaming response"
        data-glass-island="msg-streaming"
        data-glass-layer="2"
        data-glass-variant="bubble-in"
      >
        <RichMarkdown text={text} />
        {timestamp ? (
          <div className="msg-footer">
            <span className="msg-meta">{formatMessageTime(timestamp)}</span>
          </div>
        ) : null}
      </article>
    </div>
  );
}
