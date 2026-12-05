import { act, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { MockCoreBridge } from "../ipc/bridge";
import { createInitialMockData } from "../ipc/mockData";
import { commandsOf, renderApp } from "../test/renderApp";
import { render } from "@testing-library/react";
import { App } from "../App";

async function openChat(user: ReturnType<typeof userEvent.setup>, title: RegExp) {
  const list = screen.getByRole("navigation", { name: "Chat list" });
  await user.click(within(list).getByRole("button", { name: title }));
}

describe("Forum and Bot Threaded Mode topics", () => {
  it("manages topics and keeps the General topic non-deletable", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    await openChat(user, /Homies Core Lab/);
    const panel = await screen.findByLabelText("Forum and Bot Topics");

    expect(within(panel).getByRole("button", { name: /General \[General\]/ })).toBeInTheDocument();
    expect(within(panel).queryByRole("button", { name: "Delete topic General" })).toBeNull();
    expect(commandsOf(bridge, "load_forum_topics")).toEqual([
      { command: "load_forum_topics", chat_id: 1003, query: "", limit: 100 },
    ]);

    await user.type(within(panel).getByLabelText("New topic name"), "Windows Mica");
    await user.click(within(panel).getByRole("button", { name: "Add" }));
    expect(commandsOf(bridge, "create_forum_topic")).toEqual([
      { command: "create_forum_topic", chat_id: 1003, name: "Windows Mica" },
    ]);
    expect(await within(panel).findByRole("button", { name: /^Windows Mica/ })).toBeInTheDocument();

    await user.click(within(panel).getByRole("button", { name: "Reopen topic TDLib 1.8.71" }));
    expect(commandsOf(bridge, "toggle_topic_closed")).toEqual([
      { command: "toggle_topic_closed", chat_id: 1003, message_thread_id: 102, is_closed: false },
    ]);

    await user.click(within(panel).getByRole("button", { name: "Delete topic Release 1.0" }));
    expect(commandsOf(bridge, "delete_forum_topic")).toEqual([
      { command: "delete_forum_topic", chat_id: 1003, message_thread_id: 101 },
    ]);

    await user.click(within(panel).getByRole("button", { name: /General \[General\]/ }));
    const history = screen.getByLabelText("Message history");
    expect(history).toHaveTextContent("Welcome to General.");
    expect(history).not.toHaveTextContent("LTO build script verified");
  });

  it("updates a streaming draft in place and degrades a bot chat to flat mode", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const draft = createInitialMockData().snapshot.draft_streams[0];

    await openChat(user, /Ops Assistant Bot/);

    const visible = await screen.findByTestId("draft-visible-body");
    const thinking = screen.getByTestId("draft-thinking-body");
    expect(visible).toHaveTextContent(draft.visible_text);
    expect(thinking).toHaveTextContent(draft.thinking_text);

    act(() => {
      bridge.emit({
        event: "draft_stream_updated",
        draft: {
          ...draft,
          visible_text: `${draft.visible_text} Publishing checksums next.`,
          thinking_open: false,
          revision: draft.revision + 1,
        },
      });
    });

    expect(screen.getByTestId("draft-visible-body")).toBe(visible);
    expect(visible).toHaveTextContent("Publishing checksums next.");
    expect(screen.getByTestId("draft-thinking-body")).toBe(thinking);

    await user.click(screen.getByRole("button", { name: /Hide Thinking/ }));
    expect(screen.queryByTestId("draft-thinking-body")).toBeNull();
    expect(screen.getByTestId("draft-visible-body")).toBe(visible);

    act(() => {
      bridge.emit({ event: "bot_topic_degraded", chat_id: 1004, reason: "BOT_TOPIC_WRONG_HOME" });
    });
    const panel = screen.getByLabelText("Forum and Bot Topics");
    expect(within(panel).getByRole("status")).toHaveTextContent("BOT_TOPIC_WRONG_HOME");
    expect(screen.getByLabelText("Message history")).toHaveTextContent("Deploy pipeline topic active.");
  });
});

describe("Auth, proxy, and lock surfaces", () => {
  it("walks QR and phone login with the unofficial disclosure and pre-auth proxy", async () => {
    const user = userEvent.setup();
    const base = createInitialMockData().snapshot;
    const bridge = new MockCoreBridge({
      accounts: base.accounts.map((a) =>
        a.is_active ? { ...a, auth_state: { state: "wait_phone_number" } } : a,
      ),
    });
    render(<App bridge={bridge} />);

    const gate = await screen.findByRole("main", { name: "Telegram Authentication" });
    expect(within(gate).getByRole("note")).toHaveTextContent(
      "Unofficial Client Disclosure (Telegram API ToS 2.2)",
    );
    expect(screen.queryByRole("region", { name: "Chat Timeline" })).toBeNull();

    await user.click(within(gate).getByRole("button", { name: /^Proxy/ }));
    const proxy = screen.getByRole("dialog", { name: "Network and Proxy Policy" });
    await user.click(within(proxy).getByRole("button", { name: "Kill-Switch: OFF" }));
    expect(commandsOf(bridge, "set_kill_switch")).toEqual([
      { command: "set_kill_switch", enabled: true },
    ]);
    await user.click(within(proxy).getByRole("button", { name: "Install Pre-Auth Proxy" }));
    expect(commandsOf(bridge, "add_proxy")).toEqual([
      {
        command: "add_proxy",
        proxy: {
          server: "127.0.0.1",
          port: 1080,
          kind: { type: "socks5", username: null, password: null },
          enabled: true,
        },
      },
    ]);

    await user.click(within(gate).getByRole("button", { name: "Generate QR Login Token" }));
    expect(commandsOf(bridge, "request_qr_login")).toHaveLength(1);
    expect(await screen.findByTestId("qr-login-link")).toHaveTextContent("tg://login?token=");

    await user.click(within(gate).getByRole("button", { name: "Phone + 2FA" }));
    await user.type(screen.getByLabelText("Phone Number (international format)"), "+15550100");
    await user.click(screen.getByRole("button", { name: "Send Verification Code" }));
    expect(commandsOf(bridge, "set_auth_phone")).toEqual([
      { command: "set_auth_phone", phone_number: "+15550100" },
    ]);

    await user.type(
      await screen.findByLabelText("Enter Telegram login verification code"),
      "12345",
    );
    await user.click(screen.getByRole("button", { name: "Verify Code" }));
    expect(commandsOf(bridge, "submit_auth_code")).toEqual([
      { command: "submit_auth_code", code: "12345" },
    ]);

    await user.type(await screen.findByLabelText(/Two-Step Cloud Password/), "cloud-pass");
    await user.click(screen.getByRole("button", { name: "Complete 2FA Sign In" }));
    expect(commandsOf(bridge, "submit_auth_password")).toEqual([
      { command: "submit_auth_password", password: "cloud-pass" },
    ]);

    expect(await screen.findByRole("region", { name: "Chat Timeline" })).toBeInTheDocument();
  });

  it("locks and unlocks with the passcode screen", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    await user.click(screen.getByRole("button", { name: "Lock" }));
    expect(commandsOf(bridge, "lock_app")).toHaveLength(1);

    const lock = await screen.findByRole("main", { name: "Application lock screen" });
    expect(lock).toHaveTextContent("Secret Chat media cache was securely wiped on lock");
    expect(screen.queryByRole("region", { name: "Chat Timeline" })).toBeNull();

    await user.type(within(lock).getByLabelText("Local Passcode"), "open-sesame");
    await user.click(within(lock).getByRole("button", { name: "Unlock Homies" }));
    expect(commandsOf(bridge, "unlock_with_passcode")).toEqual([
      { command: "unlock_with_passcode", passcode: "open-sesame" },
    ]);
    expect(await screen.findByRole("region", { name: "Chat Timeline" })).toBeInTheDocument();
  });
});
