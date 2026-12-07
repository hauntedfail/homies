import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "../App";
import { MockCoreBridge } from "../ipc/bridge";
import { commandsOf, renderApp } from "../test/renderApp";

describe("Floating Chat Windows and spoiler reply protection", () => {
  it("opens an independent Floating Chat Window from the timeline header, sidebar hover button, and command palette", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    await user.click(screen.getByRole("button", { name: "Open in Floating Window" }));
    expect(bridge.openedWindows).toContainEqual({
      chatId: 1001,
      title: "Elena Vance",
      label: "chat-1001",
    });

    await user.click(screen.getByTestId("popout-chat-1002"));
    expect(bridge.openedWindows).toContainEqual({
      chatId: 1002,
      title: "Alex Mercer",
      label: "chat-1002",
    });

    await user.keyboard("{Control>}k{/Control}");
    const dialog = screen.getByRole("dialog", { name: "Command palette" });
    await user.click(
      within(dialog).getByRole("option", { name: /Pop Out Active Chat: Elena Vance/ }),
    );
    expect(bridge.openedWindows).toHaveLength(3);
  });

  it("renders a dedicated detached Floating Chat Window with Always-on-Top pin and main window focus", async () => {
    const user = userEvent.setup();
    const bridge = new MockCoreBridge();
    render(<App bridge={bridge} floatingChatId={1002} />);

    const floatingShell = await screen.findByTestId("floating-chat-window");
    expect(floatingShell).toBeInTheDocument();
    expect(screen.queryByLabelText("Accounts, Folders, and Planes")).toBeNull();
    expect(screen.queryByLabelText("Chats and Topics")).toBeNull();
    expect(screen.queryByRole("region", { name: "Hermes Agent Console" })).toBeNull();

    await waitFor(() =>
      expect(commandsOf(bridge, "open_chat")).toContainEqual({
        command: "open_chat",
        chat_id: 1002,
      }),
    );
    expect(screen.getByRole("heading", { name: "Alex Mercer" })).toBeInTheDocument();

    const pinBtn = screen.getByRole("button", { name: "Pin window on top" });
    expect(pinBtn).toHaveAttribute("aria-pressed", "false");
    await user.click(pinBtn);
    expect(pinBtn).toHaveAttribute("aria-pressed", "true");
    expect(bridge.windowAlwaysOnTop).toBe(true);

    await user.click(screen.getByRole("button", { name: "Show main window" }));
    expect(bridge.mainWindowFocusCount).toBe(1);
  });

  it("masks spoiler text inside quoted reply previews so hidden spoilers never leak", async () => {
    await renderApp();
    const history = screen.getByLabelText("Message history");
    const replyBars = history.querySelectorAll(".msg-reply-bar");
    for (const bar of Array.from(replyBars)) {
      expect(bar.textContent).not.toContain("zero-telemetry");
    }
  });

  it("drops the newline after a code block so no empty row renders below it", async () => {
    const { FormattedTextView } = await import("../components/FormattedTextView");
    const { container } = render(
      <FormattedTextView
        value={{
          text: "Passed.\nfn ok() {}\nSee notes.\n\nSecond paragraph.",
          entities: [{ offset: 8, length: 10, entity_type: { kind: "pre_code", language: "rust" } }],
        }}
      />,
    );
    const pre = container.querySelector("pre.pre-code-block");
    expect(pre?.querySelector("code")?.textContent).toBe("fn ok() {}");
    expect(pre?.previousSibling?.textContent).toBe("Passed.\n");
    // Only the single newline that directly follows the block is removed.
    expect(pre?.nextSibling?.textContent).toBe("See notes.\n\nSecond paragraph.");
  });
});
