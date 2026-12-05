import { useEffect, useState } from "react";
import type { CoreCommand } from "../types/core";

interface InChatSearchBarProps {
  open: boolean;
  chatId: number;
  messageThreadId: number;
  onClose: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export const SEARCH_DEBOUNCE_MS = 900;

export function InChatSearchBar({
  open,
  chatId,
  messageThreadId,
  onClose,
  onDispatch,
}: InChatSearchBarProps) {
  const [query, setQuery] = useState("");

  useEffect(() => {
    if (!open) return;
    const trimmed = query.trim();
    if (!trimmed) return;

    const timer = window.setTimeout(() => {
      void onDispatch({
        command: "search_messages",
        chat_id: chatId,
        query: trimmed,
        limit: 50,
        message_thread_id: messageThreadId,
      });
    }, SEARCH_DEBOUNCE_MS);

    return () => {
      window.clearTimeout(timer);
    };
  }, [open, query, chatId, messageThreadId, onDispatch]);

  if (!open) return null;

  return (
    <div className="pane-header" role="search" aria-label="In-chat message search">
      <input
        autoFocus
        aria-label="Search in chat"
        className="input"
        placeholder="Search messages in this chat (900ms debounce)..."
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      <span className="badge">900ms</span>
      <button type="button" className="btn btn-ghost" onClick={onClose}>
        Close
      </button>
    </div>
  );
}
