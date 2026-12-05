import { useState } from "react";
import type { DraftStreamView } from "../types/core";

interface DraftStreamCardProps {
  draft: DraftStreamView;
}

export function DraftStreamCard({ draft }: DraftStreamCardProps) {
  const [thinkingExpanded, setThinkingExpanded] = useState(draft.thinking_open);

  return (
    <section className="draft-stream-card" aria-label="Live streaming draft">
      <div className="row-between">
        <div className="row">
          <span className="badge badge-accent">STREAMING DRAFT</span>
          <span className="pane-subtitle">Rev {draft.revision}</span>
        </div>
        {draft.thinking_text && (
          <button
            type="button"
            className="btn btn-ghost"
            onClick={() => setThinkingExpanded((v) => !v)}
          >
            {thinkingExpanded ? "Hide Thinking" : "Show Thinking"}
            {draft.thinking_open ? " (Live)" : ""}
          </button>
        )}
      </div>

      {draft.thinking_text && thinkingExpanded && (
        <div className="thinking-box" data-testid="draft-thinking-body">
          <strong>Thinking: </strong>
          {draft.thinking_text}
        </div>
      )}

      {draft.visible_text && <div data-testid="draft-visible-body">{draft.visible_text}</div>}

      {draft.rich_blocks.length > 0 && (
        <div className="stack">
          {draft.rich_blocks.map((block, idx) => (
            <div key={idx} className="pane-subtitle">
              {block.kind === "divider"
                ? "---"
                : "text" in block
                  ? block.text
                  : `[${block.block_type}]`}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
