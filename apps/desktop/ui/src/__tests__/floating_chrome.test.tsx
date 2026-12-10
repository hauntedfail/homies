import { cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { MockCoreBridge } from "../ipc/mockBridge";
import { renderApp } from "../test/renderApp";

async function readStyles(): Promise<Record<string, string>> {
  const fsMod = ["node", "fs"].join(":");
  const pathMod = ["node", "path"].join(":");
  const fs = (await import(/* @vite-ignore */ fsMod)) as {
    readdirSync(dir: string): string[];
    readFileSync(filePath: string, encoding: "utf8"): string;
  };
  const path = (await import(/* @vite-ignore */ pathMod)) as {
    join(...parts: string[]): string;
    resolve(...parts: string[]): string;
  };
  const cwd = (globalThis as { process?: { cwd?: () => string } }).process?.cwd?.() ?? ".";
  const dir = path.resolve(cwd, "src/styles");
  const out: Record<string, string> = {};
  for (const name of fs.readdirSync(dir)) {
    if (name.endsWith(".css")) out[name] = fs.readFileSync(path.join(dir, name), "utf8");
  }
  return out;
}

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

describe("Floating chrome and chat rhythm invariants", () => {
  it("renders every view header inside its own floating chrome layer", async () => {
    await renderApp(new MockCoreBridge());
    await screen.findByTestId("timeline-header");

    const header = screen.getByTestId("timeline-header");
    const chrome = header.closest(".timeline-chrome");
    expect(chrome, "timeline header must live inside .timeline-chrome").not.toBeNull();

    // The scroll area is a sibling of the chrome, not a descendant: the header
    // overlays it instead of occupying a strip above it.
    const stack = chrome!.parentElement!;
    expect(stack.className).toContain("timeline-stage");
    const scroller = stack.querySelector(".timeline-messages");
    expect(scroller).not.toBeNull();
    expect(chrome!.contains(scroller!)).toBe(false);

    const sidebarHeader = document.querySelector(".pane-sidebar .pane-chrome .pane-header");
    expect(sidebarHeader, "sidebar header must be wrapped in .pane-chrome").not.toBeNull();
  });

  it("keeps the header translucent with a graduated blur instead of a solid band", async () => {
    const styles = await readStyles();
    const layout = styles["layout.css"] ?? "";
    const components = styles["components.css"] ?? "";

    const headerRule = layout.match(/\.pane-header,\n\.timeline-header \{([\s\S]*?)\n\}/)?.[1] ?? "";
    expect(headerRule).toContain("background: transparent");
    expect(headerRule).not.toMatch(/border-bottom:\s*1px/);

    const chromeRule = layout.match(/\.pane-chrome,\n\.timeline-chrome \{([\s\S]*?)\n\}/)?.[1] ?? "";
    expect(chromeRule).toContain("position: absolute");

    const blurRule = layout.match(/\.pane-chrome::before,[\s\S]*?\{([\s\S]*?)\n\}/)?.[1] ?? "";
    expect(blurRule).toContain("backdrop-filter");
    expect(blurRule).toContain("mask-image");
    expect(blurRule).toContain("linear-gradient");

    // Content reserves the measured chrome height rather than a hardcoded strip.
    expect(components).toContain("var(--timeline-chrome-height");
    expect(styles["sidebar.css"] ?? "").toContain("var(--pane-chrome-height");
    expect(styles["panels.css"] ?? "").toContain("var(--pane-chrome-height");
  });

  it("uses one 4pt rhythm scale for chat surfaces", async () => {
    const styles = await readStyles();
    const tokens = styles["tokens.css"] ?? "";
    const surfaces = styles["surfaces.css"] ?? "";
    const messages = styles["messages.css"] ?? "";

    for (const token of [
      "--rhythm-1: 4px",
      "--rhythm-2: 8px",
      "--rhythm-3: 12px",
      "--rhythm-4: 16px",
      "--chat-turn-gap",
      "--chat-cluster-gap",
      "--chat-burst-gap",
      "--chat-bubble-pad-y",
      "--chat-max-width",
    ]) {
      expect(tokens, `missing rhythm token ${token}`).toContain(token);
    }

    expect(surfaces).toContain("gap: var(--chat-cluster-gap)");
    expect(messages).toContain("var(--chat-burst-gap)");
  });
});
