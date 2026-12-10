import { useEffect } from "react";
import { isTauriEnvironment } from "../ipc/bridge";

const TAURI_DRAG_REGION_ATTR = "data-tauri-drag-region";
/** Header chrome that moves the window; keep in sync with the drag rules in `styles/layout.css`. */
const WINDOW_DRAG_REGION_SELECTOR = ".timeline-header, .pane-header";
const WINDOW_NO_DRAG_SELECTOR = "[data-no-drag]";

/**
 * WKWebView ignores `-webkit-app-region`, so CSS drag regions alone never move the macOS window.
 * Outside Tauri this hook is a no-op; inside Tauri it mirrors header drag regions onto Tauri's
 * drag-region attribute during the capture phase right before Tauri's own `mousedown` listener
 * reads the event path, while opting `[data-no-drag]` descendants out.
 */
export function useWindowDragRegions(): void {
  useEffect(() => {
    if (!isTauriEnvironment()) return;

    const markDragRegion = (event: MouseEvent) => {
      const target =
        event.target instanceof Element
          ? event.target
          : event.target instanceof Node
            ? event.target.parentElement
            : null;
      if (!target) return;

      const region = target.closest(WINDOW_DRAG_REGION_SELECTOR);
      if (region && !region.hasAttribute(TAURI_DRAG_REGION_ATTR)) {
        region.setAttribute(TAURI_DRAG_REGION_ATTR, "deep");
      }

      const dragContainer = region ?? target.closest(`[${TAURI_DRAG_REGION_ATTR}]`);
      if (dragContainer) {
        const blocked = target.closest(WINDOW_NO_DRAG_SELECTOR);
        if (
          blocked &&
          dragContainer.contains(blocked) &&
          !blocked.hasAttribute(TAURI_DRAG_REGION_ATTR)
        ) {
          blocked.setAttribute(TAURI_DRAG_REGION_ATTR, "false");
        }
      }
    };

    document.addEventListener("mousedown", markDragRegion, true);
    return () => document.removeEventListener("mousedown", markDragRegion, true);
  }, []);
}
