import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";
import { MockCoreBridge } from "../ipc/mockBridge";
import { renderApp } from "../test/renderApp";

/** Vitest stubs CSS imports, so the layout rules are read from disk (jsdom cannot lay them out). */
async function readLayoutCss(): Promise<string> {
  const fsMod = ["node", "fs"].join(":");
  const pathMod = ["node", "path"].join(":");
  const fs = (await import(/* @vite-ignore */ fsMod)) as {
    readFileSync(file: string, encoding: "utf8"): string;
  };
  const path = (await import(/* @vite-ignore */ pathMod)) as {
    resolve(...parts: string[]): string;
  };
  const cwd = (globalThis as { process?: { cwd?: () => string } }).process?.cwd?.() ?? ".";
  return fs.readFileSync(path.resolve(cwd, "src/styles/layout.css"), "utf8");
}

describe("Rich Markdown, Gateway Composer Popover, Burst Bubbles & Zero-Header Shell", () => {
  it("renders zero empty header drag bar and hosts the window controls in the single rail island", async () => {
    const bridge = new MockCoreBridge();
    const { container } = await renderApp(bridge);
    expect(screen.getByLabelText("Homies mark")).toBeInTheDocument();

    expect(container.querySelector(".window-drag-bar")).toBeNull();
    expect(container.querySelector(".window-controls-island")).toBeNull();
    expect(container.querySelector('[data-glass-island="window-controls"]')).toBeNull();

    const railCol = container.querySelector(".rail-column");
    expect(railCol).not.toBeNull();
    expect(railCol?.children).toHaveLength(1);
    expect(railCol?.querySelectorAll('[data-glass-layer="1"]')).toHaveLength(1);

    const rail = railCol?.firstElementChild;
    expect(rail).toHaveClass("pane-rail");
    expect(rail).toHaveAttribute("data-glass-island", "rail");

    const strip = rail?.querySelector("[data-window-drag-strip]");
    expect(strip).not.toBeNull();
    expect(rail?.firstElementChild).toBe(strip);
    expect(strip).toHaveAttribute("data-tauri-drag-region");
    expect(strip?.childElementCount).toBe(0);
    expect(within(rail as HTMLElement).getAllByRole("button").length).toBeGreaterThan(4);
  });

  it("reserves the traffic-light strip inside the rail only for the macOS overlay title bar", async () => {
    const layoutCss = await readLayoutCss();
    const overlayRail = layoutCss.match(
      /:root\[data-macos-overlay="true"\] \.pane-rail\s*\{([^}]*)\}/,
    );
    expect(overlayRail?.[1]).toMatch(/padding-top:\s*var\(--window-controls-strip\)/);
    expect(layoutCss).toMatch(/--window-controls-strip:\s*36px/);

    const strip = layoutCss.match(/\n\.rail-drag-strip\s*\{([^}]*)\}/);
    expect(strip?.[1]).toMatch(/display:\s*none/);
    expect(strip?.[1]).toMatch(/-webkit-app-region:\s*drag/);
    expect(layoutCss).toMatch(
      /\.pane-rail :is\(button, input, a, \[role="button"\], \[data-no-drag\]\)\s*\{\s*-webkit-app-region:\s*no-drag/,
    );
    expect(layoutCss).not.toMatch(/\.floating-chat-shell \.window-controls-island/);
    expect(layoutCss).not.toMatch(/\.rail-column\s*\{[^}]*gap:/);
  });

  it("makes the sidebar and chat headers window drag regions without capturing their controls", async () => {
    const bridge = new MockCoreBridge();
    const { container } = await renderApp(bridge);

    const sidebarHeader = container.querySelector(".pane-sidebar .pane-header");
    expect(sidebarHeader).toHaveAttribute("data-tauri-drag-region", "deep");

    const header = screen.getByTestId("timeline-header");
    fireEvent.mouseDown(within(header).getByRole("heading", { level: 1 }));
    expect(header).toHaveAttribute("data-tauri-drag-region", "deep");
    for (const control of within(header).getAllByRole("button")) {
      expect(control).not.toHaveAttribute("data-tauri-drag-region");
    }

    const composer = await screen.findByLabelText("Message composer");
    fireEvent.mouseDown(composer);
    expect(composer.closest("[data-tauri-drag-region]")).toBeNull();
    const messages = container.querySelector(".timeline-messages");
    expect(messages).not.toBeNull();
    fireEvent.mouseDown(messages as Element);
    expect(messages?.closest("[data-tauri-drag-region]")).toBeNull();

    const layoutCss = await readLayoutCss();
    const noDrag = "button, input, a, [role=\"button\"], [data-no-drag]";
    expect(layoutCss).toContain(`.pane-header :is(${noDrag})`);
    expect(layoutCss).toContain(`.timeline-header :is(${noDrag})`);
    expect(layoutCss).toMatch(
      /\.timeline-messages,\s*\.composer-island\s*\{\s*-webkit-app-region:\s*no-drag/,
    );
  });

  it("opts [data-no-drag] descendants out of a header drag region", async () => {
    const bridge = new MockCoreBridge();
    await renderApp(bridge);

    const header = screen.getByTestId("timeline-header");
    const chip = document.createElement("span");
    chip.setAttribute("data-no-drag", "");
    header.appendChild(chip);
    fireEvent.mouseDown(chip);

    expect(chip).toHaveAttribute("data-tauri-drag-region", "false");
    expect(header).toHaveAttribute("data-tauri-drag-region", "deep");
    chip.remove();
  });

  it("keeps the floating chat window to one island with no separate controls capsule", async () => {
    const bridge = new MockCoreBridge();
    const { container } = render(
      <App bridge={bridge} floatingConversationId="room:conduit-ops-council" />,
    );
    const shell = await screen.findByTestId("floating-chat-window");
    await screen.findByRole("region", { name: "Chat Timeline" });

    expect(container.querySelector(".window-controls-island")).toBeNull();
    expect(container.querySelector('[data-glass-island="window-controls"]')).toBeNull();
    expect(shell.firstElementChild).toHaveClass("timeline-stage");
    expect(shell.querySelectorAll(':scope > [data-glass-layer="1"]')).toHaveLength(1);

    const header = within(shell).getByTestId("timeline-header");
    const stage = shell.firstElementChild as HTMLElement;
    const chrome = stage?.querySelector(":scope > .timeline-chrome");
    expect(chrome?.firstElementChild).toBe(header);
    fireEvent.mouseDown(header);
    expect(header).toHaveAttribute("data-tauri-drag-region", "deep");

    expect(await readLayoutCss()).toMatch(
      /:root\[data-macos-overlay="true"\] \.floating-chat-shell \.timeline-chrome\s*\{[^}]*padding-left:\s*var\(--rail-width\)/,
    );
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
