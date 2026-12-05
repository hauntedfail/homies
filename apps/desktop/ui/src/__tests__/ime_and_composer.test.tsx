import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockCoreBridge } from "../ipc/bridge";
import { commandsOf, renderApp } from "../test/renderApp";
import type { CoreCommand } from "../types/core";

describe("IME-safe chat composer", () => {
  it("never sends on Enter during an active IME composition and sends after compositionEnd", async () => {
    const { bridge } = await renderApp();
    const composer = screen.getByLabelText("Message composer");

    fireEvent.compositionStart(composer);
    fireEvent.change(composer, { target: { value: "nihongo" } });
    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 229, isComposing: true });

    expect(commandsOf(bridge, "send_text")).toHaveLength(0);
    expect(composer).toHaveValue("nihongo");

    fireEvent.compositionEnd(composer);
    fireEvent.change(composer, { target: { value: "nihongo kakutei" } });
    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 13 });

    await waitFor(() => expect(commandsOf(bridge, "send_text")).toHaveLength(1));
    expect(commandsOf(bridge, "send_text")[0]).toMatchObject({
      chat_id: 1001,
      text: "nihongo kakutei",
      message_thread_id: 0,
      reply_to_message_id: null,
      schedule_date: null,
    });
    await waitFor(() => expect(composer).toHaveValue(""));
    const history = screen.getByLabelText("Message history");
    expect(within(history).getByText("nihongo kakutei")).toBeInTheDocument();
  });

  it("honors each IME signal on its own", async () => {
    const { bridge } = await renderApp();
    const composer = screen.getByLabelText("Message composer");
    fireEvent.change(composer, { target: { value: "henkan" } });

    // Only the composition start/end pair is observed.
    fireEvent.compositionStart(composer);
    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 13 });
    fireEvent.compositionEnd(composer);
    expect(commandsOf(bridge, "send_text")).toHaveLength(0);

    // Only the native isComposing flag is set.
    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 13, isComposing: true });
    expect(commandsOf(bridge, "send_text")).toHaveLength(0);

    // Only the legacy keyCode 229 is reported (engines that end composition before keydown).
    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 229 });
    expect(commandsOf(bridge, "send_text")).toHaveLength(0);
    expect(composer).toHaveValue("henkan");

    fireEvent.keyDown(composer, { key: "Enter", code: "Enter", keyCode: 13 });
    await waitFor(() => expect(commandsOf(bridge, "send_text")).toHaveLength(1));
    expect(commandsOf(bridge, "send_text")[0]).toMatchObject({ text: "henkan" });
  });

  it("inserts a newline on Shift+Enter and sends the multi-line text on Enter", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const composer = screen.getByLabelText("Message composer");

    await user.click(composer);
    await user.keyboard("line one{Shift>}{Enter}{/Shift}line two");

    expect(composer).toHaveValue("line one\nline two");
    expect(commandsOf(bridge, "send_text")).toHaveLength(0);

    await user.keyboard("{Enter}");
    await waitFor(() => expect(commandsOf(bridge, "send_text")).toHaveLength(1));
    expect(commandsOf(bridge, "send_text")[0]).toMatchObject({ text: "line one\nline two" });
    await waitFor(() => expect(composer).toHaveValue(""));
  });

  it("opens the slash command menu, filters it, and completes a command", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const composer = screen.getByLabelText("Message composer");

    expect(screen.queryByRole("listbox", { name: "Slash commands" })).toBeNull();

    await user.type(composer, "/");
    const menu = screen.getByRole("listbox", { name: "Slash commands" });
    expect(within(menu).getAllByRole("option")).toHaveLength(4);

    await user.type(composer, "de");
    const filtered = within(menu).getAllByRole("option");
    expect(filtered).toHaveLength(1);
    expect(filtered[0]).toHaveTextContent("/deploy");

    await user.click(filtered[0]);
    expect(composer).toHaveValue("/deploy ");
    expect(screen.queryByRole("listbox", { name: "Slash commands" })).toBeNull();
    expect(commandsOf(bridge, "send_text")).toHaveLength(0);
  });

  it("keeps the typed text when the engine rejects the send", async () => {
    class RejectingSendBridge extends MockCoreBridge {
      override async dispatch(command: CoreCommand): Promise<void> {
        if (command.command === "send_text") {
          throw new Error("Telegram connection lost");
        }
        return super.dispatch(command);
      }
    }

    const user = userEvent.setup();
    await renderApp(new RejectingSendBridge());
    const composer = screen.getByLabelText("Message composer");

    await user.type(composer, "do not lose me{Enter}");

    expect(await screen.findByTestId("plane-a-error")).toHaveTextContent("Telegram connection lost");
    expect(composer).toHaveValue("do not lose me");
    expect(screen.queryByTestId("plane-b-error")).toBeNull();
  });
});
