import { useState } from "react";
import type { CoreCommand, WaitingItemView } from "../types/core";
import { IconInfo, IconShield } from "./Icons";

interface ApprovalSheetProps {
  item: WaitingItemView;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function ApprovalSheet({ item, onDispatch }: ApprovalSheetProps) {
  const [clarifyInput, setClarifyInput] = useState("");
  const isClarify = item.kind === "clarify";
  const isDenyOpt = (opt: string) => opt === "deny" || opt === "decline";
  const orderedOptions = isClarify
    ? item.options
    : [...item.options.filter(isDenyOpt), ...item.options.filter((o) => !isDenyOpt(o))];
  const firstAllowOpt = orderedOptions.find((o) => !isDenyOpt(o));

  return (
    <div
      className="approval-sheet"
      role="region"
      aria-label={item.title}
      data-glass-island={`approval-${item.id}`}
      data-glass-layer="2"
      data-glass-variant="card"
      data-glass-interactive="true"
    >
      <div className="approval-header">
        <div className="approval-eyebrow">
          {isClarify ? <IconInfo size={13} /> : <IconShield size={13} />}
          <span>
            {item.gateway_label} · {isClarify ? "Input needed" : "Command approval"}
          </span>
        </div>
        <div className="approval-title">{item.title}</div>
        {item.detail && <div className="approval-detail">{item.detail}</div>}
      </div>

      {item.command && (
        <pre className="approval-command">
          <span className="approval-prompt-sigil" aria-hidden="true">
            $
          </span>
          <code>{item.command}</code>
        </pre>
      )}

      {isClarify && (
        <div className="approval-clarify-row">
          <input
            className="input"
            placeholder="Type custom answer or choose an option..."
            value={clarifyInput}
            onChange={(e) => setClarifyInput(e.target.value)}
          />
          {clarifyInput.trim() && (
            <button
              type="button"
              className="btn btn-accent approval-action-btn"
              onClick={() =>
                void onDispatch({
                  command: "respond_waiting",
                  item_id: item.id,
                  choice: "answer",
                  answer_text: clarifyInput,
                })
              }
            >
              Submit Answer
            </button>
          )}
        </div>
      )}

      <div className={isClarify ? "approval-footer clarify" : "approval-footer"}>
        {orderedOptions.map((opt) => {
          const btnClass = isClarify
            ? "btn approval-choice-btn"
            : isDenyOpt(opt)
              ? "btn approval-action-btn approval-btn-deny"
              : opt === firstAllowOpt
                ? "btn btn-accent approval-action-btn"
                : "btn approval-action-btn";
          return (
            <button
              key={opt}
              type="button"
              className={btnClass}
              onClick={() =>
                void onDispatch({
                  command: "respond_waiting",
                  item_id: item.id,
                  choice: opt,
                  answer_text: clarifyInput || opt,
                })
              }
            >
              {opt}
            </button>
          );
        })}
      </div>
    </div>
  );
}
