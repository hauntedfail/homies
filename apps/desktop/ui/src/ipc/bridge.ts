import type { AppStateSnapshot, CoreCommand, CoreEvent } from "../types/core";
import { MockCoreBridge } from "./mockBridge";

export interface CoreBridge {
  getSnapshot(): Promise<AppStateSnapshot>;
  dispatch(command: CoreCommand): Promise<void>;
  subscribe(listener: (event: CoreEvent) => void): () => void;
  resolveMediaUrl?(localPath: string): Promise<string>;
  readSecretMedia?(chatId: number, mediaId: string, mimeType: string): Promise<string>;
  openChatWindow?(chatId: number, title: string): Promise<string>;
  setWindowAlwaysOnTop?(alwaysOnTop: boolean): Promise<void>;
  focusMainWindow?(): Promise<void>;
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

  async resolveMediaUrl(localPath: string): Promise<string> {
    if (localPath.startsWith("data:") || localPath.startsWith("blob:")) {
      return localPath;
    }
    const { convertFileSrc } = await import("@tauri-apps/api/core");
    return convertFileSrc(localPath);
  }

  async readSecretMedia(chatId: number, mediaId: string, mimeType: string): Promise<string> {
    const { invoke } = await import("@tauri-apps/api/core");
    const raw = await invoke<ArrayBuffer | Uint8Array | number[]>("homies_read_secret_media", {
      chatId,
      mediaId,
    });
    const bytes = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
    const copy = new Uint8Array(bytes.byteLength);
    copy.set(bytes);
    const blob = new Blob([copy.buffer], { type: mimeType || "application/octet-stream" });
    return URL.createObjectURL(blob);
  }

  async openChatWindow(chatId: number, title: string): Promise<string> {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<string>("homies_open_chat_window", { chatId, title });
  }

  async setWindowAlwaysOnTop(alwaysOnTop: boolean): Promise<void> {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke<void>("homies_set_window_always_on_top", { alwaysOnTop });
  }

  async focusMainWindow(): Promise<void> {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke<void>("homies_focus_main_window");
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
