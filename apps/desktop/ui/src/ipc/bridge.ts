import type { AppStateSnapshot, CoreCommand, CoreEvent } from "../types/core";
import { MockCoreBridge } from "./mockBridge";

export interface CoreBridge {
  getSnapshot(): Promise<AppStateSnapshot>;
  dispatch(command: CoreCommand): Promise<void>;
  subscribe(listener: (event: CoreEvent) => void): () => void;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriEnvironment(): boolean {
  return typeof window !== "undefined" && typeof window.__TAURI_INTERNALS__ !== "undefined";
}

class TauriCoreBridge implements CoreBridge {
  async getSnapshot(): Promise<AppStateSnapshot> {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<AppStateSnapshot>("homies_snapshot");
  }

  async dispatch(command: CoreCommand): Promise<void> {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke<void>("homies_dispatch", { command });
  }

  subscribe(listener: (event: CoreEvent) => void): () => void {
    let active = true;
    let unlistenFn: (() => void) | null = null;

    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      const unlisten = await listen<CoreEvent>("homies://event", (ev) => {
        if (active && ev.payload) {
          listener(ev.payload);
        }
      });
      if (!active) {
        unlisten();
      } else {
        unlistenFn = unlisten;
      }
    });

    return () => {
      active = false;
      if (unlistenFn) {
        unlistenFn();
      }
    };
  }
}

export function createCoreBridge(): CoreBridge {
  if (isTauriEnvironment()) {
    return new TauriCoreBridge();
  }
  return new MockCoreBridge();
}

export { MockCoreBridge };
