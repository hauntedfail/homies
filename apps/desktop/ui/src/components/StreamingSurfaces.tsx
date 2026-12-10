import type { ToolEventView } from "../types/core";
import { ReasoningBubble } from "./ReasoningBubble";
import { RichMarkdown } from "./RichMarkdown";
import { ToolEventBubble } from "./ToolEventBubble";

interface StreamingReasoningProps {
  thinking: string;
  open: boolean;
  onToggle: () => void;
}

export function StreamingReasoning({
  thinking,
  open,
  onToggle,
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
      />
    </div>
  );
}

interface StreamingToolProps {
  tools: ToolEventView[];
}

export function StreamingTool({ tools }: StreamingToolProps) {
  if (tools.length === 0) return null;
  return (
    <div className="msg-turn-cluster streaming">
      {tools.map((tool, idx) => (
        <ToolEventBubble
          key={tool.call_id || `${tool.name}-${idx}`}
          tool={tool}
          islandId={`stream-tool-${tool.call_id || idx}`}
          streaming
        />
      ))}
    </div>
  );
}

interface StreamingTextProps {
  text: string;
}

export function StreamingText({ text }: StreamingTextProps) {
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
      </article>
    </div>
  );
}
