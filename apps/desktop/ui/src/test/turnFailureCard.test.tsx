import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { MessageBubble } from "../components/MessageBubble";
import { TimelineMessageRow } from "../components/TimelineMessageRow";
import { TurnFailureCard, classifyTurnFailure } from "../components/TurnFailureCard";
import type { UnifiedMessage } from "../types/core";

afterEach(cleanup);

function makeFailedMessage(overrides: Partial<UnifiedMessage> = {}): UnifiedMessage {
  return {
    id: "row:50",
    conversation_id: "dm:gw-local:s1",
    seq: 50,
    role: "system",
    sender_name: "Hermes",
    is_outgoing: false,
    text: "Your request was not processed. Send it again to retry.",
    tool_events: [],
    timestamp: 1765330000,
    event_kind: "turn.failed",
    failure: {
      failure_reason: "rate_limit: 429 Too Many Requests",
      failure_retryable: true,
      partial: false,
      tool_count: null,
    },
    ...overrides,
  };
}

describe("TurnFailureCard and honest failure rendering", () => {
  it("renders unprocessed failure card without generic notice and retries same intent", async () => {
    const onRetrySubmission = vi.fn().mockResolvedValue(undefined);
    const msg = makeFailedMessage();

    render(
      <TimelineMessageRow
        message={msg}
        conversation={null}
        gateways={[]}
        burstPosition="single"
        reasoningOpen={false}
        gatewayLabel="Local Hermes"
        retryIntentId="intent-123"
        retryPromptText="Check status"
        onToggleReasoning={vi.fn()}
        onReply={vi.fn()}
        onRetrySubmission={onRetrySubmission}
        onRetryAsNewTurn={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(screen.getByText("Model provider rate-limited or out of quota.")).toBeInTheDocument();
    expect(screen.queryByText(/Your request was not processed/i)).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(onRetrySubmission).toHaveBeenCalledTimes(1));
    expect(onRetrySubmission).toHaveBeenCalledWith("intent-123");
  });

  it("renders partial failure card with tool count and requires explicit confirmation", async () => {
    const onRetryIntent = vi.fn().mockResolvedValue(undefined);
    const onRetryAsNewTurn = vi.fn().mockResolvedValue(undefined);

    render(
      <TurnFailureCard
        id="fail-partial"
        failure={{
          failure_reason: "upstream connection reset",
          failure_retryable: false,
          partial: true,
          tool_count: 2,
        }}
        gatewayLabel="Local Hermes"
        retryIntentId="intent-partial"
        retryPromptText="Run deploy check"
        onRetryIntent={onRetryIntent}
        onRetryAsNewTurn={onRetryAsNewTurn}
      />,
    );

    expect(screen.getByText("Turn stopped after running tools.")).toBeInTheDocument();
    expect(screen.getByText(/2 tool call\(s\) executed before failure/i)).toBeInTheDocument();
    expect(onRetryIntent).not.toHaveBeenCalled();
    expect(onRetryAsNewTurn).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Retry as new turn" }));
    expect(onRetryAsNewTurn).not.toHaveBeenCalled();
    expect(
      screen.getByText("Tools already ran in this turn. Send prompt again as a new turn?"),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Confirm new turn" }));
    await waitFor(() => expect(onRetryAsNewTurn).toHaveBeenCalledTimes(1));
    expect(onRetryAsNewTurn).toHaveBeenCalledWith("Run deploy check");
    expect(onRetryIntent).not.toHaveBeenCalled();
  });

  it("maps failure classes according to the failure surface table", () => {
    const auth = classifyTurnFailure({
      failure_reason: "invalid_api_key: missing token",
      partial: false,
    });
    expect(auth.headline).toBe("Model configuration error.");
    expect(auth.retryable).toBe(false);

    const ctx = classifyTurnFailure({
      failure_reason: "context_length_exceeded",
      partial: false,
    });
    expect(ctx.headline).toBe("Conversation exceeds model context window.");
    expect(ctx.ctaLabel).toBe("Run /compact");

    const plain = classifyTurnFailure({
      failure_reason: null,
      partial: false,
    });
    expect(plain.headline).toBe("Turn closed before producing a reply.");
    expect(plain.retryable).toBe(true);
  });

  it("wires Retry and Cancel queued actions on outgoing MessageBubble rows", async () => {
    const onRetrySubmission = vi.fn().mockResolvedValue(undefined);
    const onCancelQueued = vi.fn().mockResolvedValue(undefined);

    const failedUserMsg: UnifiedMessage = {
      id: "client:sub-fail",
      conversation_id: "dm:gw-local:s1",
      seq: 1,
      role: "user",
      sender_name: "You",
      is_outgoing: true,
      text: "Failed send",
      tool_events: [],
      timestamp: 1765330000,
      delivery_status: "failed",
      submission_id: "sub-fail",
      event_kind: "message.user",
    };

    const queuedUserMsg: UnifiedMessage = {
      ...failedUserMsg,
      id: "client:sub-queued",
      text: "Queued send",
      delivery_status: "queued",
      submission_id: "sub-queued",
      admission_id: "adm-queued-9",
    };

    render(
      <>
        <MessageBubble
          message={failedUserMsg}
          isGroup={false}
          onReply={vi.fn()}
          onRetrySubmission={onRetrySubmission}
        />
        <MessageBubble
          message={queuedUserMsg}
          isGroup={false}
          onReply={vi.fn()}
          onCancelQueued={onCancelQueued}
        />
      </>,
    );

    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() => expect(onRetrySubmission).toHaveBeenCalledWith("sub-fail"));

    fireEvent.click(screen.getByRole("button", { name: "Cancel queued" }));
    await waitFor(() => expect(onCancelQueued).toHaveBeenCalledWith("adm-queued-9"));
  });
});
