import { useState, type FormEvent } from "react";
import type { CoreCommand, ServerPromptKind, ServerPromptRequest } from "../types/core";

interface AgentPromptCardProps {
  agentId: string;
  request: ServerPromptRequest;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function promptKindLabel(kind: ServerPromptKind): string {
  if (typeof kind === "string") return kind.toUpperCase();
  return kind.other.toUpperCase();
}

export function AgentPromptCard({ agentId, request, onDispatch }: AgentPromptCardProps) {
  const [inputValue, setInputValue] = useState("");
  const isMasked = request.kind === "sudo" || request.kind === "secret";
  const isClarify = request.kind === "clarify";

  const respond = async (result: unknown) => {
    await onDispatch({
      command: "respond_agent_prompt",
      agent_id: agentId,
      request_id: request.id,
      result,
    });
    setInputValue("");
  };

  const handleFormSubmit = async (e: FormEvent) => {
    e.preventDefault();
    if (!inputValue.trim()) return;
    await respond({ value: inputValue, approved: true });
  };

  return (
    <article className="prompt-card" data-testid={`agent-prompt-${request.id}`}>
      <div className="row-between">
        <div className="row" style={{ gap: 6 }}>
          <span className="pane-subtitle" style={{ fontFamily: "var(--font-mono)", fontSize: 11 }}>
            {request.id}
          </span>
          <span className="badge badge-warn">{promptKindLabel(request.kind)}</span>
        </div>
        <span className="pane-subtitle" style={{ fontSize: 11 }}>Interactive Request</span>
      </div>

      <div>{request.prompt}</div>

      {isMasked || (isClarify && request.options.length === 0) ? (
        <form className="row" onSubmit={handleFormSubmit}>
          <input
            aria-label={`Response for ${request.id}`}
            className="input"
            type={isMasked ? "password" : "text"}
            placeholder={isMasked ? "Enter secret / sudo value..." : "Type clarification..."}
            value={inputValue}
            onChange={(e) => setInputValue(e.target.value)}
          />
          <button type="submit" className="btn btn-accent">
            Submit
          </button>
          <button
            type="button"
            className="btn btn-danger"
            onClick={() => void respond({ approved: false, cancelled: true })}
          >
            Deny
          </button>
        </form>
      ) : (
        <div className="row-wrap">
          {request.options.length > 0 ? (
            request.options.map((option, idx) => {
              const isDeny = option.toLowerCase().includes("deny") || option.toLowerCase().includes("reject");
              const btnClass = isDeny ? "btn btn-danger" : idx === 0 ? "btn btn-accent" : "glass-pill-btn";
              return (
                <button
                  key={option}
                  type="button"
                  className={btnClass}
                  onClick={() =>
                    void respond({
                      approved: !isDeny,
                      choice: option,
                    })
                  }
                >
                  {option}
                </button>
              );
            })
          ) : (
            <>
              <button
                type="button"
                className="btn btn-accent"
                onClick={() => void respond({ approved: true })}
              >
                Approve
              </button>
              <button
                type="button"
                className="btn btn-danger"
                onClick={() => void respond({ approved: false })}
              >
                Deny
              </button>
            </>
          )}
        </div>
      )}
    </article>
  );
}
