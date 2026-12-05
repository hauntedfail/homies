import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SEARCH_DEBOUNCE_MS } from "../components/InChatSearchBar";
import { MockCoreBridge } from "../ipc/bridge";
import { commandsOf, renderApp } from "../test/renderApp";
import type { CoreCommand } from "../types/core";

afterEach(() => {
  vi.useRealTimers();
});

describe("Dual-Plane Hermes agent console", () => {
  it("renders live thinking, output, and the tool timeline", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const agentConsole = screen.getByRole("region", { name: "Hermes Agent Console" });

    expect(within(agentConsole).getByTestId("agent-thinking-body")).toHaveTextContent(
      "Checking staged migration diff before requesting operator approval on gateway restart.",
    );
    expect(within(agentConsole).getByTestId("agent-streaming-text")).toHaveTextContent(
      "Prepared release audit summary for Homies v1.",
    );

    const events = within(agentConsole).getAllByTestId("agent-tool-event");
    expect(events).toHaveLength(2);
    expect(events[0]).toHaveTextContent("read_workspace_status");
    expect(events[0]).toHaveTextContent("DONE");
    expect(events[0]).toHaveTextContent('{"target":"homies"}');
    expect(events[1]).toHaveTextContent("verify_bundle_policy");
    expect(events[1]).toHaveTextContent("RUNNING");

    await user.click(within(agentConsole).getByRole("button", { name: "Collapse Reasoning" }));
    expect(within(agentConsole).queryByTestId("agent-thinking-body")).toBeNull();
    await user.click(within(agentConsole).getByRole("button", { name: "Expand Reasoning" }));

    const session = (await bridge.getSnapshot()).agents[0];
    act(() => {
      bridge.emit({
        event: "agent_plane_updated",
        session: {
          ...session,
          streaming_thinking: `${session.streaming_thinking} Diff is clean.`,
          tool_events: [
            ...session.tool_events,
            {
              call_id: "call-3",
              name: "reload_gateway",
              arguments: {},
              output: { error: "permission denied" },
              is_error: true,
              completed: true,
            },
          ],
        },
      });
    });

    expect(within(agentConsole).getByTestId("agent-thinking-body")).toHaveTextContent(
      "Diff is clean.",
    );
    const updated = within(agentConsole).getAllByTestId("agent-tool-event");
    expect(updated).toHaveLength(3);
    expect(updated[2]).toHaveTextContent("reload_gateway");
    expect(updated[2]).toHaveTextContent("ERROR");
  });

  it("answers the interactive srq-1 approval card with respond_agent_prompt", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    const card = screen.getByTestId("agent-prompt-srq-1");
    expect(card).toHaveTextContent("srq-1");
    expect(card).toHaveTextContent("APPROVAL");
    expect(card).toHaveTextContent(
      "Approve reloading the local Hermes gateway daemon with updated TLS profile?",
    );

    await user.click(within(card).getByRole("button", { name: "Approve Once" }));

    expect(commandsOf(bridge, "respond_agent_prompt")).toEqual([
      {
        command: "respond_agent_prompt",
        agent_id: "hermes-alpha",
        request_id: "srq-1",
        result: { approved: true, choice: "Approve Once" },
      },
    ]);
    await waitFor(() => expect(screen.queryByTestId("agent-prompt-srq-1")).toBeNull());
  });

  it("masks secret prompts and submits the typed value", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    act(() => {
      bridge.emit({
        event: "agent_prompt_received",
        agent_id: "hermes-alpha",
        request: { id: "srq-2", kind: "sudo", prompt: "Enter sudo passphrase", options: [], metadata: {} },
      });
    });

    const card = await screen.findByTestId("agent-prompt-srq-2");
    const input = within(card).getByLabelText("Response for srq-2");
    expect(input).toHaveAttribute("type", "password");

    await user.type(input, "hunter-two");
    await user.click(within(card).getByRole("button", { name: "Submit" }));

    expect(commandsOf(bridge, "respond_agent_prompt")).toEqual([
      {
        command: "respond_agent_prompt",
        agent_id: "hermes-alpha",
        request_id: "srq-2",
        result: { value: "hunter-two", approved: true },
      },
    ]);
  });

  it("keeps Plane A and Plane B error banners isolated", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    const health = screen.getByLabelText("Dual-Plane Health");
    expect(health).toHaveTextContent("Plane A");
    expect(health).toHaveTextContent("READY");
    expect(health).toHaveTextContent("Plane B");
    expect(health).toHaveTextContent("1/2 LIVE");

    act(() => {
      bridge.emit({ event: "agent_error", agent_id: "hermes-alpha", message: "Gateway socket closed" });
    });

    expect(screen.getByTestId("plane-b-error")).toHaveTextContent("Gateway socket closed");
    expect(screen.queryByTestId("plane-a-error")).toBeNull();
    expect(screen.getByLabelText("Message composer")).toBeEnabled();
    expect(screen.getByLabelText("Message history")).toHaveTextContent("Release checklist");

    act(() => {
      bridge.emit({ event: "telegram_error", chat_id: 1001, message: "FLOOD_WAIT_17" });
    });

    const planeA = screen.getByTestId("plane-a-error");
    expect(planeA).toHaveTextContent("FLOOD_WAIT_17");
    expect(planeA).not.toHaveTextContent("Gateway socket closed");
    expect(screen.getByTestId("plane-b-error")).not.toHaveTextContent("FLOOD_WAIT_17");
    expect(screen.getByTestId("agent-streaming-text")).toHaveTextContent("Prepared release audit");

    await user.click(within(planeA).getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByTestId("plane-a-error")).toBeNull();
    expect(screen.getByTestId("plane-b-error")).toBeInTheDocument();
  });

  it("routes a failed Plane B command to the Plane B banner only", async () => {
    class UnreachableGatewayBridge extends MockCoreBridge {
      override async dispatch(command: CoreCommand): Promise<void> {
        if (command.command === "send_agent_message") {
          throw new Error("Hermes gateway unreachable");
        }
        return super.dispatch(command);
      }
    }

    const user = userEvent.setup();
    await renderApp(new UnreachableGatewayBridge());
    const agentComposer = screen.getByLabelText("Agent message composer");

    await user.type(agentComposer, "ping{Enter}");

    expect(await screen.findByTestId("plane-b-error")).toHaveTextContent("Hermes gateway unreachable");
    expect(screen.queryByTestId("plane-a-error")).toBeNull();
    expect(agentComposer).toHaveValue("ping");
  });

  it("guards the agent composer against IME Enter and inspects subagents", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const agentComposer = screen.getByLabelText("Agent message composer");

    fireEvent.compositionStart(agentComposer);
    fireEvent.change(agentComposer, { target: { value: "kakunin" } });
    fireEvent.keyDown(agentComposer, { key: "Enter", keyCode: 229, isComposing: true });
    expect(commandsOf(bridge, "send_agent_message")).toHaveLength(0);

    fireEvent.compositionEnd(agentComposer);
    fireEvent.keyDown(agentComposer, { key: "Enter", keyCode: 13 });
    await waitFor(() => expect(commandsOf(bridge, "send_agent_message")).toHaveLength(1));
    expect(commandsOf(bridge, "send_agent_message")[0]).toMatchObject({
      agent_id: "hermes-alpha",
      session_id: "sess-mirai-01",
      text: "kakunin",
    });

    const inspector = screen.getByLabelText("Profiles and Subagent Inspector");
    expect(inspector).toHaveTextContent("Bundle Verifier");
    await user.click(within(inspector).getAllByRole("button", { name: "Tail" })[0]);
    expect(commandsOf(bridge, "tail_subagent")).toEqual([
      { command: "tail_subagent", agent_id: "hermes-alpha", subagent_id: "sub-01" },
    ]);
    expect(await within(inspector).findByText(/\[sub-01\] Verification pass complete/)).toBeInTheDocument();

    await user.type(within(inspector).getByLabelText("Steer sub-01"), "focus on rpath");
    await user.click(within(inspector).getAllByRole("button", { name: "Steer" })[0]);
    expect(commandsOf(bridge, "steer_subagent")).toEqual([
      { command: "steer_subagent", agent_id: "hermes-alpha", subagent_id: "sub-01", message: "focus on rpath" },
    ]);

    await user.click(within(inspector).getAllByRole("button", { name: "Interrupt" })[0]);
    expect(commandsOf(bridge, "interrupt_subagent")).toEqual([
      { command: "interrupt_subagent", agent_id: "hermes-alpha", subagent_id: "sub-01" },
    ]);
  });
});

describe("Keyboard-first overlays", () => {
  it("opens the palette with Ctrl+K, filters, and executes with Enter", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });

    const dialog = screen.getByRole("dialog", { name: "Command palette" });
    for (const label of [
      /New Secret Chat/,
      /Toggle Kill-Switch/,
      /Configure Proxy/,
      /Lock App/,
      /Switch Plane: Hermes/,
      /Homies Core Lab \/ Release 1\.0/,
      /Mirai Coordinator/,
    ]) {
      expect(within(dialog).getByRole("option", { name: label })).toBeInTheDocument();
    }

    await user.type(within(dialog).getByLabelText("Palette filter"), "alex");
    const options = within(dialog).getAllByRole("option");
    expect(options).toHaveLength(1);
    expect(options[0]).toHaveTextContent("[E2EE] Alex Mercer");

    await user.keyboard("{Enter}");

    expect(commandsOf(bridge, "open_chat")).toEqual([{ command: "open_chat", chat_id: 1002 }]);
    expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();
    expect(await screen.findByText("[E2EE SINGLE-DEVICE]")).toBeInTheDocument();
  });

  it("opens the palette with Cmd+K and runs commands", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    let dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.click(within(dialog).getByRole("option", { name: /Toggle Kill-Switch/ }));
    expect(commandsOf(bridge, "set_kill_switch")).toEqual([
      { command: "set_kill_switch", enabled: true },
    ]);

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.click(within(dialog).getByRole("option", { name: /New Secret Chat/ }));
    await user.click(
      within(dialog).getByRole("option", { name: /Start Secret Chat with Elena Vance/ }),
    );
    expect(commandsOf(bridge, "create_secret_chat")).toEqual([
      { command: "create_secret_chat", user_id: 201 },
    ]);

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.click(within(dialog).getByRole("option", { name: /Switch Plane: Hermes/ }));
    expect(screen.queryByRole("region", { name: "Chat Timeline" })).toBeNull();
    expect(screen.getByRole("region", { name: "Hermes Agent Console" })).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.click(within(dialog).getByRole("option", { name: /Configure Proxy/ }));
    expect(screen.getByRole("dialog", { name: "Network and Proxy Policy" })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Network and Proxy Policy" })).toBeNull();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.type(within(dialog).getByLabelText("Palette filter"), "lock");
    expect(within(dialog).getAllByRole("option")).toHaveLength(1);
    await user.keyboard("{Enter}");

    expect(commandsOf(bridge, "lock_app")).toEqual([{ command: "lock_app" }]);
    expect(await screen.findByRole("heading", { name: "Homies Locked" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent(
      "Secret Chat media cache was securely wiped on lock",
    );
    expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();

    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();
  });

  it("debounces Ctrl+F in-chat search by 900ms before dispatching search_messages", async () => {
    expect(SEARCH_DEBOUNCE_MS).toBe(900);
    const { bridge } = await renderApp();

    vi.useFakeTimers();
    expect(screen.queryByRole("search")).toBeNull();
    fireEvent.keyDown(window, { key: "f", ctrlKey: true });

    const input = screen.getByLabelText("Search in chat");
    fireEvent.change(input, { target: { value: "rel" } });
    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(commandsOf(bridge, "search_messages")).toHaveLength(0);

    fireEvent.change(input, { target: { value: "release" } });
    act(() => {
      vi.advanceTimersByTime(899);
    });
    expect(commandsOf(bridge, "search_messages")).toHaveLength(0);

    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(commandsOf(bridge, "search_messages")).toEqual([
      {
        command: "search_messages",
        chat_id: 1001,
        query: "release",
        limit: 50,
        message_thread_id: 0,
      },
    ]);

    act(() => {
      vi.advanceTimersByTime(5000);
    });
    expect(commandsOf(bridge, "search_messages")).toHaveLength(1);

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("search")).toBeNull();
  });
});
