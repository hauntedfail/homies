import type { AppStateSnapshot, CoreCommand, CoreEvent } from "../types/core";

export function applyMockAgentCommand(
  snapshot: AppStateSnapshot,
  command: CoreCommand,
  emit: (event: CoreEvent) => void,
): boolean {
  const refreshHealth = (): void => {
    snapshot.health.hermes_total_agents = snapshot.agents.length;
    snapshot.health.hermes_connected_agents = snapshot.agents.filter((a) => a.connected).length;
  };

  switch (command.command) {
    case "register_agent": {
      const idx = snapshot.agents.findIndex((a) => a.agent_id === command.endpoint.id);
      const session = {
        agent_id: command.endpoint.id,
        display_name: command.endpoint.display_name,
        base_http_url: command.endpoint.base_http_url,
        profile: command.endpoint.profile ?? null,
        role_tag: command.endpoint.role_tag ?? null,
        enabled: command.endpoint.enabled,
        connected: false,
        streaming_thinking: "",
        streaming_text: "",
        tool_events: [],
        pending_prompts: [],
        profiles: [],
        subagents: [],
      };
      if (idx >= 0) snapshot.agents[idx] = session;
      else snapshot.agents.push(session);
      refreshHealth();
      emit({ event: "state_updated", snapshot });
      return true;
    }
    case "connect_agent": {
      const agent = snapshot.agents.find((a) => a.agent_id === command.agent_id);
      if (agent) {
        agent.connected = true;
        agent.session_id = `sess-${agent.agent_id}`;
        agent.server_version = "1.4.2";
        agent.last_error = null;
      }
      refreshHealth();
      emit({ event: "state_updated", snapshot });
      return true;
    }
    case "disconnect_agent": {
      const agent = snapshot.agents.find((a) => a.agent_id === command.agent_id);
      if (agent) {
        agent.connected = false;
        agent.active_run_id = null;
      }
      refreshHealth();
      emit({ event: "state_updated", snapshot });
      return true;
    }
    case "remove_agent":
      snapshot.agents = snapshot.agents.filter((a) => a.agent_id !== command.agent_id);
      refreshHealth();
      emit({ event: "state_updated", snapshot });
      return true;
    case "send_agent_message": {
      const agent = snapshot.agents.find((a) => a.agent_id === command.agent_id);
      if (agent) {
        agent.streaming_text = `${agent.streaming_text}\nOperator: ${command.text}`.trim();
      }
      emit({ event: "state_updated", snapshot });
      return true;
    }
    case "respond_agent_prompt": {
      const agent = snapshot.agents.find((a) => a.agent_id === command.agent_id);
      if (agent) {
        agent.pending_prompts = agent.pending_prompts.filter((p) => p.id !== command.request_id);
      }
      emit({ event: "state_updated", snapshot });
      return true;
    }
    case "tail_subagent":
      emit({
        event: "command_ack",
        command: "tail_subagent",
        correlation_id: command.subagent_id,
        detail: {
          subagent_id: command.subagent_id,
          lines: [
            `[${command.subagent_id}] Checking binary runtime links`,
            `[${command.subagent_id}] Verification pass complete`,
          ],
        },
      });
      return true;
    case "interrupt_subagent": {
      const agent = snapshot.agents.find((a) => a.agent_id === command.agent_id);
      const sub = agent?.subagents.find((s) => s.id === command.subagent_id);
      if (sub) sub.status = "interrupted";
      emit({ event: "state_updated", snapshot });
      return true;
    }
    default:
      return false;
  }
}
