import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { MockCoreBridge } from "../ipc/mockBridge";
import { renderApp } from "../test/renderApp";

describe("Rich Markdown, Gateway Composer Popover, Burst Bubbles & Zero-Header Shell", () => {
  it("renders zero empty header drag bar and places window-controls-island inside rail-column", async () => {
    const bridge = new MockCoreBridge();
    const { container } = await renderApp(bridge);
    expect(screen.getByLabelText("Homies mark")).toBeInTheDocument();

    expect(container.querySelector(".window-drag-bar")).toBeNull();
    const railCol = container.querySelector(".rail-column");
    expect(railCol).not.toBeNull();
    expect(railCol?.querySelector(".window-controls-island")).not.toBeNull();
  });

  it("renders markdown code blocks, tables, lists, and mentions inside message bubbles", async () => {
    const bridge = new MockCoreBridge();
    await renderApp(bridge);

    const composer = await screen.findByLabelText("Message composer");
    const mdSample = [
      "## Architecture Notes",
      "",
      "- Step one with `inline_code` and @alpha",
      "",
      "```rust",
      "pub fn ping() -> bool { true }",
      "```",
      "",
      "| Layer | Role |",
      "| --- | --- |",
      "| Glass | Optical refraction |",
    ].join("\n");

    fireEvent.change(composer, { target: { value: mdSample } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    expect(
      await within(timeline).findByRole("heading", { level: 2, name: "Architecture Notes" }),
    ).toBeTruthy();
    expect(within(timeline).getByText("inline_code")).toBeTruthy();
    expect(within(timeline).getByText("pub fn ping() -> bool { true }")).toBeTruthy();
    expect(within(timeline).getByText("Optical refraction")).toBeTruthy();
    expect(within(timeline).getByText("@alpha")).toBeTruthy();
  });

  it("opens the image viewer from an inline markdown image", async () => {
    const bridge = new MockCoreBridge();
    await renderApp(bridge);

    const composer = await screen.findByLabelText("Message composer");
    fireEvent.change(composer, {
      target: { value: "![diagram](https://example.com/diagram.png)" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    const image = await within(timeline).findByAltText("diagram");
    fireEvent.click(image);

    const viewer = await screen.findByRole("dialog", { name: "diagram" });
    expect(within(viewer).getByRole("button", { name: "Close image viewer" })).toBeTruthy();
    expect(within(viewer).getByText("Zoom")).toBeTruthy();
  });

  it("hides 1:1 model selector in groups and dispatches per-gateway config from ComposerControls", async () => {
    const bridge = new MockCoreBridge();
    await renderApp(bridge);

    expect(screen.queryByLabelText("Model and reasoning settings")).toBeNull();

    const sidebar = screen.getByRole("complementary", { name: "Conversations" });
    fireEvent.click(within(sidebar).getByText("m1n1 Workspace"));

    const trigger = await screen.findByLabelText("Model and reasoning settings");
    fireEvent.click(trigger);

    const sheet = await screen.findByRole("dialog", { name: "Gateway model and reasoning selector" });
    fireEvent.click(within(sheet).getByRole("option", { name: /claude-sonnet-4/i }));
    const medBtn = within(sheet).getByRole("button", { name: "Med" });
    fireEvent.click(medBtn);
    expect(medBtn.getAttribute("aria-pressed")).toBe("true");

    const configCmds = bridge.dispatchedCommands.filter((c) => c.command === "set_session_config");
    expect(configCmds).toContainEqual(
      expect.objectContaining({
        command: "set_session_config",
        conversation_id: "dm:m1n1:sess-main",
        model: "claude-sonnet-4",
        provider: "anthropic",
      }),
    );
    expect(configCmds).toContainEqual(
      expect.objectContaining({
        command: "set_session_config",
        conversation_id: "dm:m1n1:sess-main",
        reasoning_effort: "medium",
      }),
    );

    const composer = screen.getByLabelText("Message composer");
    fireEvent.change(composer, { target: { value: "Run verification" } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    await within(timeline).findByText("Run verification");
    const sendCmd = bridge.dispatchedCommands.find((c) => c.command === "send_message");
    expect(sendCmd).toMatchObject({
      command: "send_message",
      text: "Run verification",
      model: "claude-sonnet-4",
      reasoning_effort: "medium",
    });
  });

  it("groups consecutive same-sender bursts and only gives a curved tail to single/last bubbles", async () => {
    const bridge = new MockCoreBridge();
    const { container } = await renderApp(bridge);

    const composer = await screen.findByLabelText("Message composer");
    const timeline = screen.getByRole("region", { name: "Chat Timeline" });

    fireEvent.change(composer, { target: { value: "First burst message" } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));
    await within(timeline).findByText("First burst message");

    fireEvent.change(composer, { target: { value: "Second burst message" } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));
    await within(timeline).findByText("Second burst message");

    expect(container.querySelector(".msg-bubble.burst-first.outgoing")).not.toBeNull();
    expect(container.querySelector(".msg-bubble.burst-last.outgoing")).not.toBeNull();
    const firstTails = container.querySelectorAll(".msg-bubble.burst-first .msg-tail");
    const lastTails = container.querySelectorAll(".msg-bubble.burst-last .msg-tail");
    expect(firstTails.length).toBe(0);
    expect(lastTails.length).toBe(1);
  });
});
