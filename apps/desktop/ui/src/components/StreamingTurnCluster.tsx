import type { ToolEventView } from "../types/core";
import { formatMessageTime } from "../utils/time";
import { ReasoningBubble } from "./ReasoningBubble";
import { RichMarkdown } from "./RichMarkdown";
import { ToolEventBubble } from "./ToolEventBubble";

interface StreamingTurnClusterProps {
  thinking: string;
  thinkingOpen: boolean;
  onToggleThinking: () => void;
  tools: ToolEventView[];
  text: string;
  timestamp?: number;
}

export function StreamingTurnCluster({
  thinking,
  thinkingOpen,
  onToggleThinking,
  tools,
  text,
  timestamp,
}: StreamingTurnClusterProps) {
  if (!thinking && tools.length === 0 && !text) {
    return null;
  }

  return (
    <div className="msg-turn-cluster streaming" data-testid="streaming-turn-cluster">
      {thinking ? (
        <ReasoningBubble
          id="streaming"
          reasoning={thinking}
          open={thinkingOpen}
          onToggle={onToggleThinking}
          streaming
          timestamp={timestamp}
        />
      ) : null}

      {tools.map((tool, idx) => (
        <ToolEventBubble
          key={tool.call_id || `${tool.name}-${idx}`}
          tool={tool}
          islandId={`stream-tool-${tool.call_id || idx}`}
          streaming
          timestamp={timestamp}
        />
      ))}

      {text ? (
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
      ) : null}
    </div>
  );
}
