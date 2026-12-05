import { useState, type FormEvent } from "react";
import type { Dispatch } from "../state/planes";
import type { AgentSessionView } from "../types/core";

interface AgentEndpointDrawerProps {
  agents: AgentSessionView[];
  onDispatch: Dispatch;
}

function isHttpUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw);
    return parsed.protocol === "http:" || parsed.protocol === "https:";
  } catch {
    return false;
  }
}

export function AgentEndpointDrawer({ agents, onDispatch }: AgentEndpointDrawerProps) {
  const [agentId, setAgentId] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [profile, setProfile] = useState("");
  const [roleTag, setRoleTag] = useState("");
  const [sessionToken, setSessionToken] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [armedRemoveId, setArmedRemoveId] = useState<string | null>(null);

  const handleRegister = async (e: FormEvent) => {
    e.preventDefault();
    if (!agentId.trim() || !displayName.trim()) {
      setError("Endpoint id and display name are required.");
      return;
    }
    if (!isHttpUrl(baseUrl.trim())) {
      setError("Gateway base URL must start with http or https.");
      return;
    }
    setError(null);
    await onDispatch({
      command: "register_agent",
      endpoint: {
        id: agentId.trim(),
        display_name: displayName.trim(),
        base_http_url: baseUrl.trim(),
        profile: profile.trim() || null,
        enabled: true,
        role_tag: roleTag.trim() || null,
      },
      session_token: sessionToken || undefined,
    });
    setAgentId("");
    setDisplayName("");
    setBaseUrl("");
    setProfile("");
    setRoleTag("");
    setSessionToken("");
  };

  return (
    <div className="agent-card" aria-label="Hermes endpoint registry">
      <strong>Registered Endpoints ({agents.length})</strong>

      {agents.map((agent) => (
        <div key={agent.agent_id} className="tool-event-row">
          <div className="row-between">
            <div className="row-wrap">
              <strong>{agent.display_name}</strong>
              <span className={agent.connected ? "badge badge-accent" : "badge"}>
                {agent.connected ? "LIVE" : "OFFLINE"}
              </span>
            </div>
            <div className="row">
              <button
                type="button"
                className="msg-action-btn"
                onClick={() =>
                  void onDispatch(
                    agent.connected
                      ? { command: "disconnect_agent", agent_id: agent.agent_id }
                      : { command: "connect_agent", agent_id: agent.agent_id },
                  )
                }
              >
                {agent.connected ? "Disconnect" : "Connect"} {agent.agent_id}
              </button>
              <button
                type="button"
                className="msg-action-btn"
                onClick={() => {
                  if (armedRemoveId !== agent.agent_id) {
                    setArmedRemoveId(agent.agent_id);
                    return;
                  }
                  setArmedRemoveId(null);
                  void onDispatch({ command: "remove_agent", agent_id: agent.agent_id });
                }}
              >
                {armedRemoveId === agent.agent_id ? "Confirm Remove" : "Remove"}
              </button>
            </div>
          </div>
          <span className="pane-subtitle">{agent.base_http_url}</span>
        </div>
      ))}

      {error && (
        <div className="banner-alert" role="alert">
          <span>{error}</span>
        </div>
      )}

      <form className="stack" onSubmit={handleRegister} aria-label="Register Hermes endpoint">
        <div className="row">
          <input
            aria-label="Endpoint id"
            className="input"
            placeholder="Endpoint id"
            value={agentId}
            onChange={(e) => setAgentId(e.target.value)}
          />
          <input
            aria-label="Endpoint display name"
            className="input"
            placeholder="Display name"
            value={displayName}
            onChange={(e) => setDisplayName(e.target.value)}
          />
        </div>
        <input
          aria-label="Gateway base URL"
          className="input"
          placeholder="Gateway base URL (http or https)"
          value={baseUrl}
          onChange={(e) => setBaseUrl(e.target.value)}
        />
        <div className="row">
          <input
            aria-label="Hermes profile"
            className="input"
            placeholder="Profile (optional)"
            value={profile}
            onChange={(e) => setProfile(e.target.value)}
          />
          <input
            aria-label="Role tag"
            className="input"
            placeholder="Role tag (optional)"
            value={roleTag}
            onChange={(e) => setRoleTag(e.target.value)}
          />
        </div>
        <input
          aria-label="Session token"
          className="input"
          type="password"
          autoComplete="off"
          placeholder="Session token (stored in the OS keystore)"
          value={sessionToken}
          onChange={(e) => setSessionToken(e.target.value)}
        />
        <button type="submit" className="btn btn-accent">
          Register Endpoint
        </button>
      </form>
    </div>
  );
}
