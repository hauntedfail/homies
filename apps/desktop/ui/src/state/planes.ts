import type { CoreCommand } from "../types/core";

/** Fire-and-forget dispatch used by most surfaces; failures surface as plane banners. */
export type Dispatch = (command: CoreCommand) => Promise<void>;

/** Dispatch that reports success so composers can keep unsent text after a failure. */
export type DispatchWithResult = (command: CoreCommand) => Promise<boolean>;

const AGENT_PLANE_COMMANDS: ReadonlySet<CoreCommand["command"]> = new Set([
  "register_agent",
  "remove_agent",
  "connect_agent",
  "disconnect_agent",
  "send_agent_message",
  "respond_agent_prompt",
  "list_agent_profiles",
  "load_agent_transcript",
  "list_subagents",
  "tail_subagent",
  "steer_subagent",
  "interrupt_subagent",
]);

/** True when a command belongs to Plane B (Hermes) so its failures never leak into Plane A. */
export function isAgentPlaneCommand(command: CoreCommand): boolean {
  return AGENT_PLANE_COMMANDS.has(command.command);
}

export function describeDispatchFailure(err: unknown): string {
  if (err instanceof Error && err.message) return err.message;
  if (typeof err === "string" && err) return err;
  return "Command failed without an error message.";
}
