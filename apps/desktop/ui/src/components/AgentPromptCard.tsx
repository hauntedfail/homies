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
        <div className="row">
          <span className="badge badge-accent">{request.id}</span>
          <span className="badge badge-warn">{promptKindLabel(request.kind)}</span>
        </div>
        <span className="pane-subtitle">Interactive Request</span>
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
            request.options.map((option) => {
              const isDeny = option.toLowerCase().includes("deny") || option.toLowerCase().includes("reject");
              return (
                <button
                  key={option}
                  type="button"
                  className={isDeny ? "btn btn-danger" : "btn btn-accent"}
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
