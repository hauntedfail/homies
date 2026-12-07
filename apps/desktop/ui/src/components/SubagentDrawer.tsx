import { useState } from "react";
import type { CoreCommand, ProfileInfo, SubagentInfo } from "../types/core";

interface SubagentDrawerProps {
  agentId: string;
  profiles: ProfileInfo[];
  subagents: SubagentInfo[];
  tailLines: Record<string, string[]>;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function SubagentDrawer({
  agentId,
  profiles,
  subagents,
  tailLines,
  onDispatch,
}: SubagentDrawerProps) {
  const [steerInputs, setSteerInputs] = useState<Record<string, string>>({});

  return (
    <div className="stack" style={{ gap: 0 }} aria-label="Profiles and Subagent Inspector">
      <div className="agent-section first" style={{ paddingTop: 0 }}>
        <div className="row-between">
          <span className="section-heading">Profiles ({profiles.length})</span>
          <button
            type="button"
            className="btn btn-subtle-action"
            onClick={() => void onDispatch({ command: "list_agent_profiles", agent_id: agentId })}
          >
            Refresh Profiles
          </button>
        </div>
        <div className="row-wrap">
          {profiles.map((p) => (
            <span key={p.name} className={p.active ? "status-tag accent" : "status-tag"}>
              {p.display_name ?? p.name}
              {p.model ? ` · ${p.model}` : ""}
            </span>
          ))}
          {profiles.length === 0 && <span className="pane-subtitle">No cached profiles</span>}
        </div>
      </div>

      <div className="agent-section">
        <div className="row-between">
          <span className="section-heading">Subagents ({subagents.length})</span>
          <button
            type="button"
            className="btn btn-subtle-action"
            onClick={() => void onDispatch({ command: "list_subagents", agent_id: agentId })}
          >
            Refresh Subagents
          </button>
        </div>

        {subagents.map((sub) => (
          <div key={sub.id} className="tool-event-row">
            <div className="row-between">
              <div className="row">
                <strong>{sub.role ?? sub.id}</strong>
                <span className="status-tag">{sub.status ?? "unknown"}</span>
              </div>
              <div className="row">
                <button
                  type="button"
                  className="btn btn-subtle-action"
                  onClick={() =>
                    void onDispatch({
                      command: "tail_subagent",
                      agent_id: agentId,
                      subagent_id: sub.id,
                    })
                  }
                >
                  Tail
                </button>
                <button
                  type="button"
                  className="btn btn-subtle-action"
                  onClick={() =>
                    void onDispatch({
                      command: "interrupt_subagent",
                      agent_id: agentId,
                      subagent_id: sub.id,
                    })
                  }
                >
                  Interrupt
                </button>
              </div>
            </div>

            <div className="row">
              <input
                aria-label={`Steer ${sub.id}`}
                className="input"
                style={{ padding: "4px 7px", fontSize: 12 }}
                placeholder="Steer guidance..."
                value={steerInputs[sub.id] ?? ""}
                onChange={(e) =>
                  setSteerInputs((prev) => ({ ...prev, [sub.id]: e.target.value }))
                }
              />
              <button
                type="button"
                className="btn"
                onClick={() => {
                  const message = (steerInputs[sub.id] ?? "").trim();
                  if (!message) return;
                  void onDispatch({
                    command: "steer_subagent",
                    agent_id: agentId,
                    subagent_id: sub.id,
                    message,
                  });
                  setSteerInputs((prev) => ({ ...prev, [sub.id]: "" }));
                }}
              >
                Steer
              </button>
            </div>

            {tailLines[sub.id] && tailLines[sub.id].length > 0 && (
              <pre className="pre-code-block" style={{ margin: "4px 0 0" }}>
                <code>{tailLines[sub.id].join("\n")}</code>
              </pre>
            )}
          </div>
        ))}
        {subagents.length === 0 && <span className="pane-subtitle">No active subagents</span>}
      </div>
    </div>
  );
}
