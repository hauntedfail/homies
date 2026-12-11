import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { HomiesMark } from "../components/HomiesMark";
import { renderApp } from "../test/renderApp";

async function readBrandLogoSvg(): Promise<string> {
  const fsMod = ["node", "fs"].join(":");
  const pathMod = ["node", "path"].join(":");
  const fs = (await import(/* @vite-ignore */ fsMod)) as {
    readFileSync(file: string, encoding: "utf8"): string;
  };
  const path = (await import(/* @vite-ignore */ pathMod)) as {
    resolve(...parts: string[]): string;
  };
  const cwd = (globalThis as { process?: { cwd?: () => string } }).process?.cwd?.() ?? ".";
  return fs.readFileSync(path.resolve(cwd, "../../../assets/brand/homies-logo.svg"), "utf8");
}

describe("HomiesMark brand SVG integration", () => {
  it("inlines the tracked brand SVG with its distinctive chain/ring markup", async () => {
    const brandSvg = await readBrandLogoSvg();
    const chainFacePathMatch = brandSvg.match(/d="(M-1\.56 -0\.14[^"]+)"/);
    expect(chainFacePathMatch).not.toBeNull();
    const distinctivePath = chainFacePathMatch![1];

    const { container } = render(<HomiesMark size={30} />);
    const svg = screen.getByRole("img", { name: "Homies mark" });

    expect(svg.tagName.toLowerCase()).toBe("svg");
    expect(svg).toHaveAttribute("width", "30");
    expect(svg).toHaveAttribute("height", "30");
    expect(svg).toHaveAttribute("viewBox", "0 0 48 48");
    expect(container.querySelector("img")).toBeNull();
    expect(svg.innerHTML).toContain(distinctivePath);
    expect(svg.innerHTML).not.toContain("hm-knuckle-");
  });

  it("scopes SVG ids per instance so two marks never collide", () => {
    const { container } = render(
      <div>
        <HomiesMark size={30} />
        <HomiesMark size={44} />
      </div>,
    );

    const marks = screen.getAllByRole("img", { name: "Homies mark" });
    expect(marks).toHaveLength(2);
    expect(marks[0]).toHaveAttribute("width", "30");
    expect(marks[1]).toHaveAttribute("width", "44");

    const allIds = Array.from(container.querySelectorAll("[id]")).map((el) =>
      el.getAttribute("id"),
    );
    expect(allIds.length).toBeGreaterThan(20);
    expect(new Set(allIds).size).toBe(allIds.length);

    for (const mark of marks) {
      const localIds = new Set(
        Array.from(mark.querySelectorAll("[id]")).map((el) => el.getAttribute("id")),
      );
      for (const refMatch of mark.innerHTML.matchAll(/url\(#([^)]+)\)/g)) {
        expect(localIds.has(refMatch[1])).toBe(true);
      }
      for (const useEl of Array.from(mark.querySelectorAll("use"))) {
        const href = useEl.getAttribute("href");
        expect(href).toMatch(/^#/);
        expect(localIds.has(href!.slice(1))).toBe(true);
      }
    }
  });

  it("renders in both GatewayRail (30px) and LockScreen (44px)", async () => {
    await renderApp();

    const railMark = screen.getByRole("img", { name: "Homies mark" });
    expect(railMark).toHaveAttribute("width", "30");
    expect(railMark).toHaveAttribute("height", "30");

    fireEvent.click(screen.getByRole("button", { name: "Lock Homies" }));
    expect(await screen.findByRole("heading", { name: "Homies Locked" })).toBeInTheDocument();

    const lockMark = screen.getByRole("img", { name: "Homies mark" });
    expect(lockMark).toHaveAttribute("width", "44");
    expect(lockMark).toHaveAttribute("height", "44");
  });
});
