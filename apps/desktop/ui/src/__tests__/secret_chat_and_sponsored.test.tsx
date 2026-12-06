import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { createInitialMockData } from "../ipc/mockData";
import { commandsOf, renderApp } from "../test/renderApp";

async function openChat(user: ReturnType<typeof userEvent.setup>, title: RegExp) {
  const list = screen.getByRole("navigation", { name: "Chat list" });
  await user.click(within(list).getByRole("button", { name: title }));
}

describe("Secret Chat surfaces", () => {
  it("renders the E2EE header, vaulted media, and screenshot notice", async () => {
    const user = userEvent.setup();
    await renderApp();

    const list = screen.getByRole("navigation", { name: "Chat list" });
    expect(within(list).getByRole("button", { name: /Alex Mercer/ })).toHaveTextContent("[E2EE]");

    await openChat(user, /Alex Mercer/);

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    expect(within(timeline).getByRole("heading", { name: "Alex Mercer" })).toBeInTheDocument();
    expect(within(timeline).getByText("[E2EE SINGLE-DEVICE]")).toBeInTheDocument();
    expect(within(timeline).getAllByText("[VAULTED]").length).toBeGreaterThanOrEqual(1);
    expect(
      await within(timeline).findByAltText(/Vault-decrypted topology diagram/i),
    ).toBeInTheDocument();
    expect(
      within(timeline).getByText("Peer captured a screenshot in this Secret Chat"),
    ).toBeInTheDocument();
  });

  it("renders inline photos in DM, opens the fullscreen Lightbox, and renders voice playback controls", async () => {
    const user = userEvent.setup();
    await renderApp();

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    const photo = await within(timeline).findByAltText(/Floating Liquid Glass surface pass/i);
    expect(photo.tagName).toBe("IMG");
    expect(within(timeline).getByRole("button", { name: "Play audio" })).toBeInTheDocument();

    await user.click(photo);
    const lightbox = await screen.findByRole("dialog", { name: "Media Lightbox" });
    expect(within(lightbox).getByRole("img")).toBeInTheDocument();
    await user.click(within(lightbox).getByRole("button", { name: "Close Lightbox" }));
    expect(screen.queryByRole("dialog", { name: "Media Lightbox" })).toBeNull();
  });

  it("shows the 4x4 fingerprint grid, grouped hex, and single-device notice", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const expected = createInitialMockData().snapshot.secret_fingerprints["77"];

    await openChat(user, /Alex Mercer/);
    await user.click(screen.getByRole("button", { name: "Verify Key" }));

    const dialog = await screen.findByRole("dialog", {
      name: "Secret Chat Encryption Key Fingerprint",
    });
    const cells = within(dialog).getAllByTestId("fingerprint-cell");
    expect(cells).toHaveLength(16);
    expect(cells.map((cell) => Number(cell.getAttribute("data-tone")))).toEqual(
      expected.grid_4x4.flat(),
    );
    for (const cell of cells) {
      expect(cell.className).toMatch(/tone-[0-3]/);
    }
    expect(within(dialog).getByTestId("secret-fingerprint-hex")).toHaveTextContent(
      "A7C4 91E2 0F38 5B6D 44A0 7C19 E82B 3D94",
    );
    expect(within(dialog).getByText(expected.single_device_notice)).toBeInTheDocument();
    expect(commandsOf(bridge, "inspect_secret_chat_fingerprint")).toEqual([
      { command: "inspect_secret_chat_fingerprint", secret_chat_id: 77 },
    ]);

    await user.click(within(dialog).getByRole("button", { name: "Close" }));
    expect(
      screen.queryByRole("dialog", { name: "Secret Chat Encryption Key Fingerprint" }),
    ).toBeNull();
  });

  it("dispatches set_chat_auto_delete_time when the TTL changes", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    await openChat(user, /Alex Mercer/);
    const ttl = screen.getByLabelText("Self-destruct TTL");
    expect(ttl).toHaveValue("300");
    expect(within(ttl).getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Off",
      "30s",
      "5m",
      "1h",
      "24h",
      "7d",
    ]);

    await user.selectOptions(ttl, "3600");

    expect(commandsOf(bridge, "set_chat_auto_delete_time")).toEqual([
      { command: "set_chat_auto_delete_time", chat_id: 1002, ttl: 3600 },
    ]);
    await waitFor(() => expect(ttl).toHaveValue("3600"));
  });

  it("dispatches close_secret_chat only after the shred is confirmed", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();

    await openChat(user, /Alex Mercer/);
    await user.click(screen.getByRole("button", { name: "Close & Shred" }));
    expect(commandsOf(bridge, "close_secret_chat")).toHaveLength(0);

    await user.click(screen.getByRole("button", { name: "Confirm Shred" }));
    expect(commandsOf(bridge, "close_secret_chat")).toEqual([
      { command: "close_secret_chat", secret_chat_id: 77, chat_id: 1002 },
    ]);

    expect(await screen.findByTestId("secret-closed-notice")).toBeInTheDocument();
    expect(screen.queryByLabelText("Message composer")).toBeNull();
    expect(screen.queryByRole("button", { name: "Close & Shred" })).toBeNull();
  });
});

describe("Channel Sponsored Messages", () => {
  it("renders the official sponsored message unmodified and reports the view", async () => {
    const user = userEvent.setup();
    const { bridge } = await renderApp();
    const sponsored = createInitialMockData().snapshot.sponsored_messages["1005"][0];
    const body = sponsored.message.content.kind === "text" ? sponsored.message.content.text.text : "";
    expect(body).not.toBe("");

    expect(screen.queryByRole("article", { name: "Sponsored Message" })).toBeNull();

    await openChat(user, /Telegram Engineering Dispatch/);

    const card = await screen.findByRole("article", { name: "Sponsored Message" });
    expect(within(card).getByText("Sponsored")).toBeInTheDocument();
    expect(within(card).getByText(sponsored.message.sponsor_title)).toBeInTheDocument();
    expect(within(card).getByText(body)).toBeInTheDocument();
    expect(within(card).getByText(sponsored.message.additional_info ?? "")).toBeInTheDocument();
    expect(commandsOf(bridge, "load_sponsored_messages")).toEqual([
      { command: "load_sponsored_messages", chat_id: 1005 },
    ]);

    await user.click(within(card).getByRole("button", { name: "Open / Mark Viewed" }));

    expect(commandsOf(bridge, "view_sponsored_message")).toEqual([
      {
        command: "view_sponsored_message",
        chat_id: 1005,
        message_id: 99001,
        is_media_click: false,
        from_fullscreen: false,
      },
    ]);
    expect(await within(card).findByRole("button", { name: "Viewed" })).toBeInTheDocument();
    expect(within(card).getByText(body)).toBeInTheDocument();
  });

  it("blocks unsafe javascript: text_url links and surfaces post-login About ToS 2.2 disclosure", async () => {
    const user = userEvent.setup();
    const { render } = await import("@testing-library/react");
    const { FormattedTextView } = await import("../components/FormattedTextView");

    const { container } = render(
      <FormattedTextView
        value={{
          text: "click safe and bad",
          entities: [
            {
              offset: 6,
              length: 4,
              entity_type: { kind: "text_url", url: "https://example.com/docs" },
            },
            {
              offset: 15,
              length: 3,
              entity_type: { kind: "text_url", url: "javascript:alert(1)" },
            },
          ],
        }}
      />,
    );
    const anchors = container.querySelectorAll("a");
    expect(anchors.length).toBe(1);
    expect(anchors[0].getAttribute("href")).toBe("https://example.com/docs");
    expect(container.textContent).toContain("bad");

    await renderApp();
    await user.click(screen.getByRole("button", { name: "About" }));
    const dialog = await screen.findByRole("dialog", { name: "About Homies" });
    expect(within(dialog).getByText(/Telegram API ToS 2\.2/)).toBeInTheDocument();
  });
});
