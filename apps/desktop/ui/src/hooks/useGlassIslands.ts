import { useEffect, useRef } from "react";
import {
  isTauriEnvironment,
  type CoreBridge,
  type GlassIslandRect,
  type RenderMode,
  type ThemeMode,
} from "../ipc/bridge";

function clipToScrollContainer(el: HTMLElement, box: DOMRect): DOMRect | null {
  let left = box.left;
  let top = box.top;
  let right = box.right;
  let bottom = box.bottom;

  let parent = el.parentElement;
  while (parent) {
    if (parent.dataset.glassClip === "true") {
      const clip = parent.getBoundingClientRect();
      left = Math.max(left, clip.left);
      top = Math.max(top, clip.top);
      right = Math.min(right, clip.right);
      bottom = Math.min(bottom, clip.bottom);
    }
    parent = parent.parentElement;
  }
  const width = right - left;
  const height = bottom - top;
  if (width < 4 || height < 4) return null;
  return new DOMRect(left, top, width, height);
}

function collectIslandRects(): GlassIslandRect[] {
  const nodes = document.querySelectorAll<HTMLElement>("[data-glass-island]");
  const rects: GlassIslandRect[] = [];

  for (const el of nodes) {
    const id = el.dataset.glassIsland;
    if (!id) continue;
    const rawBox = el.getBoundingClientRect();
    if (rawBox.width < 2 || rawBox.height < 2) continue;
    const box = clipToScrollContainer(el, rawBox);
    if (!box) continue;

    const computedRadius = Number.parseFloat(getComputedStyle(el).borderTopLeftRadius);
    const radius = Number.isFinite(computedRadius) ? Math.round(computedRadius) : 16;
    const parsedLayer = Number.parseInt(el.dataset.glassLayer ?? "1", 10);
    const layer = Number.isFinite(parsedLayer) ? Math.min(3, Math.max(1, parsedLayer)) : 1;

    rects.push({
      id,
      x: Math.round(box.left),
      y: Math.round(box.top),
      width: Math.round(box.width),
      height: Math.round(box.height),
      radius,
      variant: el.dataset.glassVariant ?? "regular",
      interactive: el.dataset.glassInteractive === "true",
      layer,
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
      attributeFilter: ["data-glass-island", "data-glass-layer", "class"],
    });

    window.addEventListener("resize", scheduleFlush);
    document.addEventListener("scroll", scheduleFlush, true);

    return () => {
      if (rafId) cancelAnimationFrame(rafId);
      window.removeEventListener("resize", scheduleFlush);
      document.removeEventListener("scroll", scheduleFlush, true);
      resizeObserver?.disconnect();
      mutationObserver?.disconnect();
    };
  }, [bridge, theme, renderMode, layoutKey, glassEnvKey]);
}
