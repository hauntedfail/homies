/** Detached Tauri window routes: `?window=chat` and `?window=call`. */

export function parseFloatingConversationId(): string | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  if (params.get("window") !== "chat") return null;
  return params.get("convId") ?? params.get("chatId");
}

export function parseCallConversationId(): string | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  if (params.get("window") !== "call") return null;
  return params.get("convId");
}
