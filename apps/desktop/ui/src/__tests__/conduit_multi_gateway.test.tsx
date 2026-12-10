import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";
import { MockCoreBridge } from "../ipc/bridge";
import { renderApp } from "../test/renderApp";

describe("Homies Conduit multi-gateway shell", () => {
  it("shows conversations across all gateways on one screen and filters by gateway", async () => {
    await renderApp();

    const sidebar = screen.getByLabelText("Conversations");
    expect(within(sidebar).getByText("Ops Council")).toBeInTheDocument();
    expect(within(sidebar).getByText("Nightly Triage")).toBeInTheDocument();
    expect(within(sidebar).getByText("m1n1 Workspace")).toBeInTheDocument();
    expect(within(sidebar).getByText("VPS Honcho Check")).toBeInTheDocument();

    const filterVps = screen.getByRole("button", { name: "Filter by btcvps" });
    fireEvent.click(filterVps);

    expect(within(sidebar).getByText("Nightly Triage")).toBeInTheDocument();
    expect(within(sidebar).getByText("VPS Honcho Check")).toBeInTheDocument();
    expect(within(sidebar).queryByText("m1n1 Workspace")).not.toBeInTheDocument();

    fireEvent.click(filterVps);
    expect(within(sidebar).getByText("m1n1 Workspace")).toBeInTheDocument();
  });

  it("displays SUBJECT BRIDGE notice when viewing a bridged member copy room", async () => {
    await renderApp();

    const sidebar = screen.getByLabelText("Conversations");
    fireEvent.click(within(sidebar).getByText("Nightly Triage"));

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    expect(await within(timeline).findByText("BRIDGE COPY")).toBeInTheDocument();
    expect(within(timeline).getByText("SUBJECT BRIDGE")).toBeInTheDocument();
  });

  it("opens Cmd+K palette and Cmd+F in-chat search, plus supports detached floating window mode", async () => {
    await renderApp();

    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const palette = await screen.findByRole("dialog", { name: "Command Palette" });
    expect(within(palette).getByText("m1n1 Workspace")).toBeInTheDocument();
    fireEvent.click(within(palette).getByText("m1n1 Workspace"));

    const timeline = screen.getByRole("region", { name: "Chat Timeline" });
    expect(await within(timeline).findByRole("heading", { name: "m1n1 Workspace" })).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "f", metaKey: true });
    const searchInput = await screen.findByLabelText("Search in chat");
    fireEvent.change(searchInput, { target: { value: "clippy" } });
    expect(within(timeline).getByText("1 matches")).toBeInTheDocument();

    const floatingBridge = new MockCoreBridge();
    render(<App bridge={floatingBridge} floatingConversationId="room:conduit-ops-council" />);
    const floatingHeading = await screen.findAllByRole("heading", { name: "Ops Council" });
    expect(floatingHeading.length).toBeGreaterThanOrEqual(1);
    expect(screen.getByRole("button", { name: "Pin Top" })).toBeInTheDocument();
  });
});
