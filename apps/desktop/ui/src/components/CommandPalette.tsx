import { useEffect, useMemo, useState, type KeyboardEvent } from "react";
import type { GatewayView, UnifiedConversationSummary } from "../types/core";

interface CommandPaletteProps {
  open: boolean;
  conversations: UnifiedConversationSummary[];
  gateways: GatewayView[];
  onClose: () => void;
  onOpenConversation: (conversationId: string) => void;
  onOpenGateways: () => void;
  onOpenNewGroup: () => void;
  onOpenNewChat: () => void;
}

interface PaletteRow {
  id: string;
  label: string;
  hint: string;
  badge?: string;
  run: () => void;
}

export function CommandPalette({
  open,
  conversations,
  gateways,
  onClose,
  onOpenConversation,
  onOpenGateways,
  onOpenNewGroup,
  onOpenNewChat,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);

  const items = useMemo<PaletteRow[]>(() => {
    const q = query.trim().toLowerCase();
    const rows: PaletteRow[] = [
      {
        id: "act:new-group",
        label: "New Multiplayer Group Chat",
        hint: "Action",
        run: () => {
          onClose();
          onOpenNewGroup();
        },
      },
      {
        id: "act:new-chat",
        label: "New 1:1 Hermes Chat",
        hint: "Action",
        run: () => {
          onClose();
          onOpenNewChat();
        },
      },
      {
        id: "act:gateways",
        label: "Manage Gateways & Links",
        hint: `${gateways.filter((g) => g.connected).length}/${gateways.length} connected`,
        run: () => {
          onClose();
          onOpenGateways();
        },
      },
      ...conversations.map((c) => ({
        id: `conv:${c.id}`,
        label: c.title,
        hint: c.gateway_labels.join(" + "),
        badge: c.kind === "group" ? "GROUP" : "CHAT",
        run: () => {
          onClose();
          onOpenConversation(c.id);
        },
      })),
    ];

    if (!q) return rows;
    return rows.filter(
      (r) => r.label.toLowerCase().includes(q) || r.hint.toLowerCase().includes(q),
    );
  }, [
    query,
    conversations,
    gateways,
    onClose,
    onOpenConversation,
    onOpenGateways,
    onOpenNewGroup,
    onOpenNewChat,
  ]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query, open]);

  if (!open) return null;

  const handleKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIdx((i) => (items.length ? (i + 1) % items.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIdx((i) => (items.length ? (i - 1 + items.length) % items.length : 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      items[selectedIdx]?.run();
    } else if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Command Palette">
      <div className="modal-card" style={{ width: "min(520px, 92vw)" }}>
        <input
          autoFocus
          aria-label="Command palette search"
          className="input"
          placeholder="Jump to group, chat, or gateway action..."
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleKeyDown}
        />

        <div className="stack" style={{ maxHeight: 320, overflowY: "auto", gap: 2 }}>
          {items.map((item, idx) => (
            <button
              key={item.id}
              type="button"
              className={idx === selectedIdx ? "palette-item selected" : "palette-item"}
              onClick={item.run}
            >
              <span className="palette-item-label">{item.label}</span>
              <span className="row" style={{ gap: 6 }}>
                {item.badge && <span className="badge">{item.badge}</span>}
                <span className="pane-subtitle palette-item-hint">{item.hint}</span>
              </span>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
