import { useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";

/**
 * Tracks the rendered height of a pane's floating chrome (header plus any
 * sub-headers) so the scrolling content below can reserve exactly enough top
 * inset. Chrome overlays the scroll area instead of stacking above it, so the
 * inset has to be measured rather than guessed: banners, search bars, and group
 * strips appear conditionally and wrap at narrow widths.
 */
export function useChromeHeight<T extends HTMLElement>(): {
  chromeRef: RefObject<T | null>;
  chromeHeight: number;
} {
  const chromeRef = useRef<T | null>(null);
  const [chromeHeight, setChromeHeight] = useState(0);

  useLayoutEffect(() => {
    const el = chromeRef.current;
    if (!el) return;

    const apply = () => {
      const next = Math.round(el.getBoundingClientRect().height);
      setChromeHeight((prev) => (prev === next ? prev : next));
    };

    apply();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(apply);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  return { chromeRef, chromeHeight };
}
