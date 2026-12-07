import { useState, type KeyboardEvent } from "react";
import type { Dispatch, DispatchWithResult } from "../state/planes";
import { useImeGuard } from "../state/useImeGuard";
import type { AgentSessionView, AgentToolEventView } from "../types/core";
import { AgentEndpointDrawer } from "./AgentEndpointDrawer";
import { AgentPromptCard } from "./AgentPromptCard";
import { IconChevron, IconSend } from "./Icons";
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

  const liveCount = agents.filter((a) => a.connected).length;

  return (
    <section className="pane-console" aria-label="Hermes Agent Console">
      <header className="pane-header">
        <div className="row" style={{ gap: 8, minWidth: 0 }}>
          <h2 className="pane-title">Hermes</h2>
          <span className={liveCount > 0 ? "status-tag ok" : "status-tag"}>
            {liveCount}/{agents.length} Live
          </span>
        </div>
        <button
          type="button"
          className="btn btn-ghost"
          aria-expanded={drawerOpen}
          onClick={() => setDrawerOpen((v) => !v)}
        >
          {drawerOpen ? "Hide Endpoints" : "Endpoints"}
        </button>
      </header>

      <div className="console-scroll">
        {planeError && (
          <div className="banner-alert" role="alert" data-testid="plane-b-error" style={{ marginBottom: 10 }}>
            <span>
              <strong>Plane B (Hermes):</strong> {planeError}
            </span>
            <button type="button" className="btn btn-ghost" onClick={onDismissPlaneError}>
              Dismiss
            </button>
          </div>
        )}

        <div className="segmented-bar" role="tablist" aria-label="Hermes sister agents">
          {agents.map((item) => (
            <button
              key={item.agent_id}
              type="button"
              role="tab"
              aria-selected={agent?.agent_id === item.agent_id}
              className={agent?.agent_id === item.agent_id ? "segmented-item active" : "segmented-item"}
              onClick={() => onSelectAgent(item.agent_id)}
            >
              {item.display_name} · {item.connected ? "Live" : "Offline"}
            </button>
          ))}
        </div>

        {drawerOpen && (
          <div className="agent-section">
            <AgentEndpointDrawer agents={agents} onDispatch={onDispatch} />
          </div>
        )}

        {!agent ? (
          <div className="agent-section first">
            <span className="pane-subtitle">
              No Hermes endpoints registered. Open Endpoints to register a gateway.
            </span>
          </div>
        ) : (
          <>
            <div className="agent-section first">
              <div className="row-between">
                <span className="meta-text" style={{ fontFamily: "var(--font-mono)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  {agent.role_tag ? `${agent.role_tag} · ` : ""}
                  {agent.profile || "default"}
                  {agent.session_id ? ` · ${agent.session_id}` : ""}
                </span>
                <div className="row" style={{ gap: 6, flexShrink: 0 }}>
                  {agent.run_status && (
                    <span
                      className={
                        agent.run_status.toLowerCase() === "running"
                          ? "status-tag warn"
                          : "status-tag accent"
                      }
                    >
                      {agent.run_status.toUpperCase()}
                    </span>
                  )}
                  <button
                    type="button"
                    className="btn btn-ghost"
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
              </div>
            </div>

            {agent.last_error && (
              <div className="banner-alert" role="alert" data-testid="agent-last-error" style={{ marginBottom: 8 }}>
                <span>{agent.last_error}</span>
              </div>
            )}

            {agent.pending_prompts.map((request) => (
              <div className="agent-section" key={request.id}>
                <AgentPromptCard
                  agentId={agent.agent_id}
                  request={request}
                  onDispatch={onDispatch}
                />
              </div>
            ))}

            <div className="agent-section" aria-label="Live agent output">
              <span className="section-heading">Output</span>
              <div className="stream-output" data-testid="agent-streaming-text">
                {agent.streaming_text || "Waiting for message deltas."}
              </div>
            </div>

            <div className="agent-section">
              <div className="row-between">
                <span className="section-heading">Reasoning</span>
                <button
                  type="button"
                  className="btn btn-ghost"
                  aria-expanded={thinkingOpen}
                  onClick={() => setThinkingOpen((v) => !v)}
                >
                  <IconChevron size={13} open={thinkingOpen} />
                  {thinkingOpen ? "Collapse Reasoning" : "Expand Reasoning"}
                </button>
              </div>
              {thinkingOpen && (
                <div className="thinking-box" data-testid="agent-thinking-body">
                  {agent.streaming_thinking || "No reasoning stream for the active run."}
                </div>
              )}
            </div>

            <div className="agent-section" aria-label="Tool timeline">
              <span className="section-heading">
                Tools ({agent.tool_events.length})
              </span>
              {agent.tool_events.map((event) => (
                <div
                  key={event.call_id}
                  className={event.is_error ? "tool-event-row err" : "tool-event-row"}
                  data-testid="agent-tool-event"
                >
                  <div className="row-between">
                    <strong>{event.name}</strong>
                    <span
                      className={
                        event.is_error
                          ? "status-tag danger"
                          : !event.completed
                            ? "status-tag warn"
                            : "status-tag ok"
                      }
                    >
                      {toolPhase(event)}
                    </span>
                  </div>
                  <div className="tool-mono-line">{compactJson(event.arguments)}</div>
                  {event.completed && compactJson(event.output) && (
                    <span className="meta-text">Result: {compactJson(event.output)}</span>
                  )}
                </div>
              ))}
              {agent.tool_events.length === 0 && (
                <span className="pane-subtitle">No tool calls in this session.</span>
              )}
            </div>

            <div className="agent-section">
              <SubagentDrawer
                agentId={agent.agent_id}
                profiles={agent.profiles}
                subagents={agent.subagents}
                tailLines={subagentTail}
                onDispatch={onDispatch}
              />
            </div>
          </>
        )}
      </div>

      {agent && (
        <div className="composer-bar">
          <div className="composer-input-row">
            <div className="composer-pill">
              <textarea
                aria-label="Agent message composer"
                className="composer-textarea"
                rows={1}
                disabled={!agent.connected}
                placeholder={
                  agent.connected
                    ? `Ask ${agent.display_name}...`
                    : "Connect this agent to send messages."
                }
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                {...ime.compositionProps}
                onKeyDown={handleKeyDown}
              />
            </div>
            <button
              type="button"
              className={draft.trim() && agent.connected ? "icon-btn send-ready" : "icon-btn send-idle"}
              aria-label="Send to Agent"
              disabled={!agent.connected}
              onClick={() => void sendMessage()}
            >
              <IconSend size={17} />
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
