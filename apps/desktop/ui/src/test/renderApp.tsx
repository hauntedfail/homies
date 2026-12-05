import { render, screen } from "@testing-library/react";
import { App } from "../App";
import { MockCoreBridge } from "../ipc/bridge";
import type { CoreCommand } from "../types/core";

/** Renders the full shell against the in-memory bridge and waits for the first snapshot. */
export async function renderApp(bridge: MockCoreBridge = new MockCoreBridge()) {
  const view = render(<App bridge={bridge} />);
  await screen.findByRole("region", { name: "Chat Timeline" });
  return { bridge, ...view };
}

/** Returns every dispatched command with the given wire name, in dispatch order. */
export function commandsOf<K extends CoreCommand["command"]>(
  bridge: MockCoreBridge,
  name: K,
): Extract<CoreCommand, { command: K }>[] {
  return bridge.dispatchedCommands.filter(
    (c): c is Extract<CoreCommand, { command: K }> => c.command === name,
  );
}
