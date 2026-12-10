import { useEffect, useRef } from "react";
import {
  isTauriEnvironment,
  type CoreBridge,
  type GlassIslandRect,
  type RenderMode,
  type ThemeMode,
} from "../ipc/bridge";

function collectIslandRects(): GlassIslandRect[] {
  const nodes = document.querySelectorAll<HTMLElement>("[data-glass-island]");
  const rects: GlassIslandRect[] = [];

  for (const el of nodes) {
    const id = el.dataset.glassIsland;
    if (!id) continue;
    const box = el.getBoundingClientRect();
    if (box.width < 2 || box.height < 2) continue;

    const computedRadius = Number.parseFloat(getComputedStyle(el).borderTopLeftRadius);
    const radius = Number.isFinite(computedRadius) ? Math.round(computedRadius) : 16;

    rects.push({
      id,
      x: Math.round(box.left),
      y: Math.round(box.top),
      width: Math.round(box.width),
      height: Math.round(box.height),
      radius,
      variant: el.dataset.glassVariant ?? "regular",
      interactive: el.dataset.glassInteractive === "true",
    });
  }

  return rects;
}

export function useGlassIslands(
  bridge: CoreBridge,
  theme: ThemeMode,
  renderMode: RenderMode,
  layoutKey: string,
  glassEnvKey = "",
) {
  const lastSignatureRef = useRef<string>("");

  useEffect(() => {
    if (!isTauriEnvironment() || !bridge.syncGlassIslands) return;

    const nativeActive = renderMode === "native";
    let rafId = 0;

    const flush = () => {
      rafId = 0;
      const islands = nativeActive ? collectIslandRects() : [];
      const signature = JSON.stringify({ islands, theme, nativeActive, glassEnvKey });
      if (signature === lastSignatureRef.current) return;
      lastSignatureRef.current = signature;
      void bridge.syncGlassIslands?.(islands, theme, nativeActive).catch(() => {});
    };

    const scheduleFlush = () => {
      if (rafId) cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(flush);
    };

    scheduleFlush();

    const resizeObserver =
      typeof ResizeObserver !== "undefined"
        ? new ResizeObserver(() => scheduleFlush())
        : null;

    if (resizeObserver) {
      for (const el of document.querySelectorAll<HTMLElement>("[data-glass-island]")) {
        resizeObserver.observe(el);
      }
    }

    const mutationObserver =
      typeof MutationObserver !== "undefined"
        ? new MutationObserver(() => {
            if (resizeObserver) {
              resizeObserver.disconnect();
              for (const el of document.querySelectorAll<HTMLElement>("[data-glass-island]")) {
                resizeObserver.observe(el);
              }
            }
            scheduleFlush();
          })
        : null;

    mutationObserver?.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["data-glass-island"],
    });

    window.addEventListener("resize", scheduleFlush);

    return () => {
      if (rafId) cancelAnimationFrame(rafId);
      window.removeEventListener("resize", scheduleFlush);
      resizeObserver?.disconnect();
      mutationObserver?.disconnect();
    };
  }, [bridge, theme, renderMode, layoutKey, glassEnvKey]);
}
