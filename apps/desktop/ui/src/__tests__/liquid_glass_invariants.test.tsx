import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { MockCoreBridge } from "../ipc/mockBridge";
import { renderApp } from "../test/renderApp";

interface MinimalFs {
  readdirSync(dir: string): string[];
  readFileSync(filePath: string, encoding: "utf8"): string;
}

interface MinimalPath {
  join(...parts: string[]): string;
  resolve(...parts: string[]): string;
}

async function readAllCssFiles(): Promise<{ name: string; content: string }[]> {
  const fsMod = ["node", "fs"].join(":");
  const pathMod = ["node", "path"].join(":");
  const fs = (await import(/* @vite-ignore */ fsMod)) as MinimalFs;
  const path = (await import(/* @vite-ignore */ pathMod)) as MinimalPath;

  const cwd =
    (globalThis as { process?: { cwd?: () => string } }).process?.cwd?.() ?? ".";
  const stylesDir = path.resolve(cwd, "src/styles");
  return fs
    .readdirSync(stylesDir)
    .filter((f) => f.endsWith(".css"))
    .sort()
    .map((name) => ({
      name,
      content: fs.readFileSync(path.join(stylesDir, name), "utf8"),
    }));
}

describe("Liquid Glass & Zero-Fill Invariants", () => {
  it("contains zero pure white fills across all stylesheets", async () => {
    const files = await readAllCssFiles();
    expect(files.length).toBeGreaterThanOrEqual(8);
    const pureWhiteRegex = /#fff\b|#ffffff\b|rgba?\(\s*255\s*,\s*255\s*,\s*255\b/i;
    for (const file of files) {
      expect(file.content.length, `${file.name} should be non-empty`).toBeGreaterThan(20);
      expect(file.content, `pure white fill found in ${file.name}`).not.toMatch(pureWhiteRegex);
    }
  });

  it("forces transparent surface variables and disables CSS backdrop-filter in native mode", async () => {
    const files = await readAllCssFiles();
    const tokens = files.find((f) => f.name === "tokens.css")?.content ?? "";
    const nativeBlockMatch = tokens.match(
      /:root\[data-render-mode="native"\][^{]*\{([\s\S]*?)\}/,
    );
    expect(nativeBlockMatch, "native render-mode token override block missing").not.toBeNull();
    const block = nativeBlockMatch?.[1] ?? "";
    for (const tokenName of [
      "--bg-window",
      "--window-bed",
      "--bg-rail",
      "--bg-sidebar",
      "--bg-stage",
      "--bg-canvas",
      "--bg-chrome",
      "--bg-console",
      "--bg-selected",
      "--bg-active-row",
      "--bg-bubble-in",
      "--bg-bubble-out",
      "--bg-modal",
      "--bg-popover",
      "--cta-bg",
      "--avatar-0",
    ]) {
      expect(block).toMatch(new RegExp(`${tokenName}:\\s*transparent;`));
    }

    expect(tokens).toMatch(
      /:root\[data-render-mode="native"\][\s\S]*backdrop-filter:\s*none\s*!important;/,
    );
  });

  it("uses zero background color on selected chat rows, rail tabs, and composer selections", async () => {
    const files = await readAllCssFiles();
    const cssAll = files.map((f) => f.content).join("\n");
    for (const selector of [
      ".chat-row.active",
      ".rail-tab-btn.active",
      ".rail-gw-btn.active",
      ".rail-icon-btn.active",
      ".composer-popover-item.selected",
      ".effort-step.active",
    ]) {
      const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const match = cssAll.match(new RegExp(`${escaped}\\s*\\{([\\s\\S]*?)\\}`));
      expect(match, `missing CSS rule for ${selector}`).not.toBeNull();
      expect(match?.[1] ?? "", `${selector} must use background: transparent`).toMatch(
        /background:\s*transparent;/,
      );
    }
  });

  it("mounts stacked Layer 1..3 glass islands in native mode and isolates per-gateway model catalogs", async () => {
    document.documentElement.dataset.renderMode = "native";
    const bridge = new MockCoreBridge();
    const { container } = await renderApp(bridge);

    const layer1Islands = container.querySelectorAll('[data-glass-layer="1"]');
    expect(layer1Islands.length).toBeGreaterThanOrEqual(4);

    // Group room keeps Layer 2 selected chat row and hides 1:1 composer model trigger.
    expect(container.querySelector('.chat-row.active[data-glass-layer="2"]')).not.toBeNull();
    expect(screen.queryByLabelText("Model and reasoning settings")).toBeNull();

    // Switch to m1n1 direct chat -> shows m1n1 gateway's Sibyl/Anthropic/Google models.
    const sidebar = screen.getByRole("complementary", { name: "Conversations" });
    fireEvent.click(within(sidebar).getByText("m1n1 Workspace"));
    const trigger = await screen.findByLabelText("Model and reasoning settings");
    fireEvent.click(trigger);
    const sheet = await screen.findByRole("dialog", { name: "Gateway model and reasoning selector" });
    expect(sheet.getAttribute("data-glass-layer")).toBe("3");
    expect(within(sheet).getByText("group/makima")).toBeInTheDocument();
    expect(within(sheet).queryByText("qwen3-32b")).toBeNull();

    // Switch to btcvps direct chat -> swaps cleanly to btcvps's own catalog without cross-gateway leak.
    fireEvent.click(within(sidebar).getByText("VPS Honcho Check"));
    const vpsTrigger = await screen.findByLabelText("Model and reasoning settings");
    fireEvent.click(vpsTrigger);
    const vpsSheet = await screen.findByRole("dialog", { name: "Gateway model and reasoning selector" });
    expect(within(vpsSheet).getByText("qwen3-32b")).toBeInTheDocument();
    expect(within(vpsSheet).queryByText("group/makima")).toBeNull();
    delete document.documentElement.dataset.renderMode;
  });
});
