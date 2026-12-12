import { useRef, useState } from "react";
import type { TurnFailureView } from "../types/core";
import { formatMessageTime } from "../utils/time";
import { IconInfo } from "./Icons";

export type FailureClassKind =
  | "partial"
  | "disconnected"
  | "permission_denied"
  | "approval_timeout"
  | "submit_timeout"
  | "rate_limit"
  | "auth_error"
  | "context_length"
  | "remote_attachment"
  | "unprocessed";

export interface FailureCopy {
  kind: FailureClassKind;
  partial: boolean;
  headline: string;
  detail: string;
  ctaLabel: string | null;
  retryable: boolean;
}

export function classifyTurnFailure(
  failure: TurnFailureView,
  gatewayLabel = "gateway",
): FailureCopy {
  const rawReason = (failure.failure_reason ?? "").trim();
  const code = (failure.failure_code ?? "").trim();
  const haystack = `${code} ${rawReason}`.toLowerCase();
  const toolCount = failure.tool_count ?? 0;
  const isPartial = Boolean(failure.partial || toolCount > 0);

  if (isPartial) {
    const toolPrefix =
      toolCount > 0 ? `${toolCount} tool call(s) executed before failure` : "Tools ran before failure";
    const detail = rawReason
      ? `${toolPrefix}: ${rawReason}. Review tool output before re-sending.`
      : `${toolPrefix}. Review tool output before re-sending.`;
    return {
      kind: "partial",
      partial: true,
      headline: "Turn stopped after running tools.",
      detail,
      ctaLabel: "Retry as new turn",
      retryable: failure.failure_retryable ?? false,
    };
  }

  if (/(disconnect|closed|websocket|offline|connection)/.test(haystack)) {
    return {
      kind: "disconnected",
      partial: false,
      headline: "Not sent — gateway disconnected.",
      detail: `Reconnecting to ${gatewayLabel}; your message is preserved.${rawReason ? ` (${rawReason})` : ""}`,
      ctaLabel: "Retry now",
      retryable: failure.failure_retryable ?? true,
    };
  }

  if (/(permission_denied|not subscribed|unsubscribed)/.test(haystack)) {
    return {
      kind: "permission_denied",
      partial: false,
      headline: "Session subscription expired.",
      detail: "Re-attaching to session automatically; click Retry if needed.",
      ctaLabel: "Retry",
      retryable: failure.failure_retryable ?? true,
    };
  }

  if (/(approval_timeout|clarify_timeout)/.test(haystack)) {
    return {
      kind: "approval_timeout",
      partial: false,
      headline: "Turn timed out waiting for your input.",
      detail: rawReason || "The interactive prompt expired before a response arrived.",
      ctaLabel: "Retry turn",
      retryable: failure.failure_retryable ?? true,
    };
  }

  if (/(timeout|timed out)/.test(haystack)) {
    return {
      kind: "submit_timeout",
      partial: false,
      headline: "Verifying delivery with gateway…",
      detail: "Checking receipt before retrying so work is not duplicated.",
      ctaLabel: failure.failure_retryable ? "Retry" : null,
      retryable: Boolean(failure.failure_retryable),
    };
  }

  if (/(rate_limit|rate limit|quota_exceeded|quota|overloaded|\b429\b|\b529\b)/.test(haystack)) {
    return {
      kind: "rate_limit",
      partial: false,
      headline: "Model provider rate-limited or out of quota.",
      detail: `${rawReason ? `${rawReason}. ` : ""}Nothing ran yet.`,
      ctaLabel: "Retry",
      retryable: failure.failure_retryable ?? true,
    };
  }

  if (/(auth_error|invalid_api_key|api key|unauthorized|model_not_found|model not found)/.test(haystack)) {
    return {
      kind: "auth_error",
      partial: false,
      headline: "Model configuration error.",
      detail: `${rawReason ? `${rawReason}. ` : ""}Change model or provider credentials first.`,
      ctaLabel: failure.failure_retryable ? "Retry" : null,
      retryable: Boolean(failure.failure_retryable),
    };
  }

  if (/(context_length_exceeded|context length|context window|too many tokens)/.test(haystack)) {
    return {
      kind: "context_length",
      partial: false,
      headline: "Conversation exceeds model context window.",
      detail: "Compact the session or switch to a larger-context model.",
      ctaLabel: "Run /compact",
      retryable: false,
    };
  }

  if (/(attachment|loopback|local disk|session authority)/.test(haystack)) {
    return {
      kind: "remote_attachment",
      partial: false,
      headline: "Attachments require a local gateway or upload support.",
      detail: `${gatewayLabel} cannot read local disk paths.`,
      ctaLabel: null,
      retryable: false,
    };
  }

  return {
    kind: "unprocessed",
    partial: false,
    headline: "Turn closed before producing a reply.",
    detail: rawReason || "No tools ran before the turn closed.",
    ctaLabel: "Retry",
    retryable: failure.failure_retryable ?? true,
  };
}

interface TurnFailureCardProps {
  id: string;
  failure: TurnFailureView;
  gatewayLabel?: string;
  timestamp?: number;
  retryIntentId?: string | null;
  retryPromptText?: string | null;
  onRetryIntent?: (intentId: string) => Promise<void>;
  onRetryAsNewTurn?: (text: string) => Promise<void>;
  onRunCompact?: () => Promise<void>;
}

export function TurnFailureCard({
  id,
  failure,
  gatewayLabel,
  timestamp,
  retryIntentId,
  retryPromptText,
  onRetryIntent,
  onRetryAsNewTurn,
  onRunCompact,
}: TurnFailureCardProps) {
  const [confirmingPartial, setConfirmingPartial] = useState(false);
  const [pending, setPending] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const inFlightRef = useRef(false);

  const copy = classifyTurnFailure(failure, gatewayLabel);
  const canRetrySameIntent = !copy.partial && copy.retryable && Boolean(retryIntentId && onRetryIntent);
  const canFallbackNewTurn = !copy.partial && copy.retryable && !retryIntentId && Boolean(retryPromptText && onRetryAsNewTurn);
  const canPartialNewTurn = copy.partial && Boolean(retryPromptText && onRetryAsNewTurn);
  const canCompact = copy.kind === "context_length" && Boolean(onRunCompact);

  const runAction = async (fn: () => Promise<void>) => {
    if (inFlightRef.current) return;
    inFlightRef.current = true;
    setPending(true);
    setActionError(null);
    try {
      await fn();
      setConfirmingPartial(false);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      inFlightRef.current = false;
      setPending(false);
    }
  };

  return (
    <section
      className={`event-surface turn-failure-card ${copy.partial ? "partial" : "unprocessed"}`}
      data-surface="failed-turn"
      data-failure-partial={copy.partial ? "true" : "false"}
      data-failure-kind={copy.kind}
      role="region"
      aria-label={copy.headline}
      data-glass-island={`failed-${id}`}
      data-glass-layer="2"
      data-glass-variant="card"
    >
      <div className="turn-failure-head">
        <span className="turn-failure-title-row">
          <IconInfo size={14} className="turn-failure-icon" />
          <strong className="turn-failure-headline">{copy.headline}</strong>
        </span>
        <span className="turn-failure-badges">
          <span className={copy.partial ? "status-tag warn" : "status-tag danger"}>
            {copy.partial ? "PARTIAL" : "FAILED"}
          </span>
          {timestamp ? (
            <span className="event-surface-time">{formatMessageTime(timestamp)}</span>
          ) : null}
        </span>
      </div>

      <p className="turn-failure-detail">{copy.detail}</p>

      {confirmingPartial && (
        <div className="turn-failure-confirm" role="alertdialog" aria-label="Confirm new turn">
          <span className="turn-failure-confirm-copy">
            Tools already ran in this turn. Send prompt again as a new turn?
          </span>
          <div className="turn-failure-actions">
            <button
              type="button"
              className="btn btn-accent"
              disabled={pending}
              onClick={() => void runAction(() => onRetryAsNewTurn!(retryPromptText!))}
            >
              {pending ? "Sending…" : "Confirm new turn"}
            </button>
            <button
              type="button"
              className="btn btn-ghost"
              disabled={pending}
              onClick={() => setConfirmingPartial(false)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {!confirmingPartial && (canRetrySameIntent || canFallbackNewTurn || canPartialNewTurn || canCompact) && (
        <div className="turn-failure-actions">
          {canRetrySameIntent && (
            <button
              type="button"
              className="btn btn-accent"
              disabled={pending}
              onClick={() => void runAction(() => onRetryIntent!(retryIntentId!))}
            >
              {pending ? "Retrying…" : (copy.ctaLabel ?? "Retry")}
            </button>
          )}
          {canFallbackNewTurn && (
            <button
              type="button"
              className="btn btn-accent"
              disabled={pending}
              onClick={() => void runAction(() => onRetryAsNewTurn!(retryPromptText!))}
            >
              {pending ? "Retrying…" : (copy.ctaLabel ?? "Retry")}
            </button>
          )}
          {canPartialNewTurn && (
            <button
              type="button"
              className="btn"
              disabled={pending}
              onClick={() => setConfirmingPartial(true)}
            >
              {copy.ctaLabel ?? "Retry as new turn"}
            </button>
          )}
          {canCompact && (
            <button
              type="button"
              className="btn btn-accent"
              disabled={pending}
              onClick={() => void runAction(() => onRunCompact!())}
            >
              {pending ? "Running…" : "Run /compact"}
            </button>
          )}
        </div>
      )}

      {actionError && (
        <div className="turn-failure-error" role="alert">
          {actionError}
        </div>
      )}
    </section>
  );
}
