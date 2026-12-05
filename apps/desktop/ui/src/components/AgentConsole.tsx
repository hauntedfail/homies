import { useState, type KeyboardEvent } from "react";
import type { Dispatch, DispatchWithResult } from "../state/planes";
import { useImeGuard } from "../state/useImeGuard";
import type { AgentSessionView, AgentToolEventView } from "../types/core";
import { AgentEndpointDrawer } from "./AgentEndpointDrawer";
import { AgentPromptCard } from "./AgentPromptCard";
import { SubagentDrawer } from "./SubagentDrawer";

interface AgentConsoleProps {
  agents: AgentSessionView[];
  selectedAgentId: string | null;
  onSelectAgent: (agentId: string) => void;
  planeError: string | null;
  onDismissPlaneError: () => void;
  subagentTail: Record<string, string[]>;
  onDispatch: Dispatch;
  onSubmitCommand: DispatchWithResult;
}

function toolPhase(event: AgentToolEventView): string {
  if (!event.completed) return "RUNNING";
  return event.is_error ? "ERROR" : "DONE";
}

function compactJson(value: unknown): string {
  if (value === null || value === undefined) return "";
  try {
    return JSON.stringify(value);
  } catch {
    return String(value);
  }
}

export function AgentConsole({
  agents,
  selectedAgentId,
  onSelectAgent,
  planeError,
  onDismissPlaneError,
  subagentTail,
  onDispatch,
  onSubmitCommand,
}: AgentConsoleProps) {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [thinkingOpen, setThinkingOpen] = useState(true);
  const [draft, setDraft] = useState("");
  const ime = useImeGuard();

  const agent = agents.find((a) => a.agent_id === selectedAgentId) ?? agents[0] ?? null;

  const sendMessage = async () => {
    const text = draft.trim();
    if (!agent || !agent.connected || !text) return;
    const ok = await onSubmitCommand({
      command: "send_agent_message",
      agent_id: agent.agent_id,
      session_id: agent.session_id ?? undefined,
      text,
    });
    if (ok) setDraft("");
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (ime.isImeKeyEvent(e)) return;
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void sendMessage();
    }
  };

  return (
    <section className="glass-pane" aria-label="Hermes Agent Console">
      <header className="pane-header">
        <div className="row-wrap">
          <h2 className="pane-title">Hermes Agent Console</h2>
          <span className="badge badge-accent">PLANE B</span>
        </div>
        <button
          type="button"
          className="btn"
          aria-expanded={drawerOpen}
          onClick={() => setDrawerOpen((v) => !v)}
        >
          {drawerOpen ? "Hide Endpoints" : "Endpoints"}
        </button>
      </header>

      <div className="scroll-region">
        {planeError && (
          <div className="banner-alert" role="alert" data-testid="plane-b-error">
            <span>
              <strong>Plane B (Hermes):</strong> {planeError}
            </span>
            <button type="button" className="btn btn-ghost" onClick={onDismissPlaneError}>
              Dismiss
            </button>
          </div>
        )}

        <div className="row-wrap" role="tablist" aria-label="Hermes sister agents">
          {agents.map((item) => (
            <button
              key={item.agent_id}
              type="button"
              role="tab"
              aria-selected={agent?.agent_id === item.agent_id}
              className={agent?.agent_id === item.agent_id ? "btn btn-accent" : "btn"}
              onClick={() => onSelectAgent(item.agent_id)}
            >
              {item.display_name} {item.connected ? "[LIVE]" : "[OFFLINE]"}
            </button>
          ))}
        </div>

        {drawerOpen && <AgentEndpointDrawer agents={agents} onDispatch={onDispatch} />}

        {!agent ? (
          <span className="pane-subtitle">
            No Hermes endpoints registered. Open Endpoints to register a gateway.
          </span>
        ) : (
          <>
            <div className="agent-card">
              <div className="row-between">
                <div className="row-wrap">
                  <strong>{agent.display_name}</strong>
                  {agent.role_tag && <span className="badge">{agent.role_tag}</span>}
                  {agent.run_status && (
                    <span className="badge badge-accent">RUN {agent.run_status.toUpperCase()}</span>
                  )}
                </div>
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    void onDispatch(
                      agent.connected
                        ? { command: "disconnect_agent", agent_id: agent.agent_id }
                        : { command: "connect_agent", agent_id: agent.agent_id },
                    )
                  }
                >
                  {agent.connected ? "Disconnect" : "Connect"}
                </button>
              </div>
              <span className="pane-subtitle">
                {agent.profile ? `Profile ${agent.profile}` : "Default profile"}
                {agent.session_id ? ` | Session ${agent.session_id}` : ""}
                {agent.server_version ? ` | Gateway ${agent.server_version}` : ""}
              </span>
            </div>

            {agent.last_error && (
              <div className="banner-alert" role="alert" data-testid="agent-last-error">
                <span>{agent.last_error}</span>
              </div>
            )}

            {agent.pending_prompts.map((request) => (
              <AgentPromptCard
                key={request.id}
                agentId={agent.agent_id}
                request={request}
                onDispatch={onDispatch}
              />
            ))}

            <div className="agent-card">
              <div className="row-between">
                <strong>Thinking</strong>
                <button
                  type="button"
                  className="btn btn-ghost"
                  aria-expanded={thinkingOpen}
                  onClick={() => setThinkingOpen((v) => !v)}
                >
                  {thinkingOpen ? "Collapse Reasoning" : "Expand Reasoning"}
                </button>
              </div>
              {thinkingOpen && (
                <div className="thinking-box" data-testid="agent-thinking-body">
                  {agent.streaming_thinking || "No reasoning stream for the active run."}
                </div>
              )}
            </div>

            <div className="agent-card" aria-label="Live agent output">
              <strong>Live Output</strong>
              <div className="stream-output" data-testid="agent-streaming-text">
                {agent.streaming_text || "Waiting for message deltas."}
              </div>
            </div>

            <div className="agent-card" aria-label="Tool timeline">
              <strong>Tool Timeline ({agent.tool_events.length})</strong>
              {agent.tool_events.map((event) => (
                <div
                  key={event.call_id}
                  className={event.is_error ? "tool-event-row err" : "tool-event-row"}
                  data-testid="agent-tool-event"
                >
                  <div className="row-between">
                    <strong>{event.name}</strong>
                    <span className={event.is_error ? "badge badge-danger" : "badge"}>
                      {toolPhase(event)}
                    </span>
                  </div>
                  <code className="inline-code">{compactJson(event.arguments)}</code>
                  {event.completed && compactJson(event.output) && (
                    <span className="pane-subtitle">Result: {compactJson(event.output)}</span>
                  )}
                </div>
              ))}
              {agent.tool_events.length === 0 && (
                <span className="pane-subtitle">No tool calls in this session.</span>
              )}
            </div>

            <SubagentDrawer
              agentId={agent.agent_id}
              profiles={agent.profiles}
              subagents={agent.subagents}
              tailLines={subagentTail}
              onDispatch={onDispatch}
            />
          </>
        )}
      </div>

      {agent && (
        <div className="composer-bar">
          <div className="row" style={{ alignItems: "flex-end" }}>
            <textarea
              aria-label="Agent message composer"
              className="textarea"
              rows={2}
              disabled={!agent.connected}
              placeholder={
                agent.connected
                  ? `Message ${agent.display_name} (Enter to send, Shift+Enter newline)...`
                  : "Connect this agent to send messages."
              }
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              {...ime.compositionProps}
              onKeyDown={handleKeyDown}
            />
            <button
              type="button"
              className="btn btn-accent"
              disabled={!agent.connected}
              onClick={() => void sendMessage()}
            >
              Send to Agent
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
