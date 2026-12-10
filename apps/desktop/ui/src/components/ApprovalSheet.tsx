import { useRef, useState } from "react";
import type { CoreCommand, WaitingItemView } from "../types/core";
import { IconInfo, IconShield } from "./Icons";

interface ApprovalSheetProps {
  item: WaitingItemView;
  onDispatch: (command: CoreCommand) => Promise<void>;
  /** A dispatch that rejects on failure, so the card can show the reason inline. */
  onRespond?: (command: CoreCommand) => Promise<void>;
}

export function ApprovalSheet({ item, onDispatch, onRespond }: ApprovalSheetProps) {
  const [clarifyInput, setClarifyInput] = useState("");
  const [pending, setPending] = useState(false);
  const [outcome, setOutcome] = useState<{ ok: boolean; text: string } | null>(null);
  const inFlight = useRef(false);
  const isClarify = item.kind === "clarify";
  const isDenyOpt = (opt: string) => opt === "deny" || opt === "decline";
  const orderedOptions = isClarify
    ? item.options
    : [...item.options.filter(isDenyOpt), ...item.options.filter((o) => !isDenyOpt(o))];
  const firstAllowOpt = orderedOptions.find((o) => !isDenyOpt(o));

  const respond = async (choice: string, answer?: string) => {
    // A ref, not state: two clicks in one frame share the same stale state.
    if (inFlight.current || outcome?.ok) return;
    inFlight.current = true;
    setPending(true);
    setOutcome(null);
    const command: CoreCommand = {
      command: "respond_waiting",
      item_id: item.id,
      choice,
      ...(answer ? { answer_text: answer } : {}),
    };
    try {
      await (onRespond ?? onDispatch)(command);
      // The core drops a card it answered; if this one is still mounted the
      // snapshot has not caught up yet. Say so instead of inviting a second tap.
      setOutcome({ ok: true, text: "Answered. Refreshing…" });
      setPending(false);
    } catch (err) {
      inFlight.current = false;
      setOutcome({
        ok: false,
        text: err instanceof Error ? err.message : String(err),
      });
      setPending(false);
    }
  };

  return (
    <div
      className="approval-sheet"
      role="region"
      aria-label={item.title}
      aria-busy={pending}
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
            disabled={pending || Boolean(outcome?.ok)}
            onChange={(e) => setClarifyInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && clarifyInput.trim()) {
                void respond("answer", clarifyInput);
              }
            }}
          />
          {clarifyInput.trim() && (
            <button
              type="button"
              className="btn btn-accent approval-action-btn"
              disabled={pending || Boolean(outcome?.ok)}
              onClick={() => void respond("answer", clarifyInput)}
            >
              {pending ? "Sending…" : "Submit Answer"}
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
              disabled={pending || Boolean(outcome?.ok)}
              onClick={() => void respond(opt, isClarify ? clarifyInput || opt : undefined)}
            >
              {pending ? "Sending…" : opt}
            </button>
          );
        })}
      </div>

      {outcome && (
        <div
          className={outcome.ok ? "approval-outcome ok" : "approval-outcome error"}
          role="status"
        >
          {outcome.text}
        </div>
      )}
    </div>
  );
}
