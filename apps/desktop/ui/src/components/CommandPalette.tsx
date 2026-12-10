import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { useModalDismiss } from "../hooks/useModalDismiss";
import type { RenderMode, ThemeMode } from "../ipc/bridge";
import { useImeGuard } from "../state/useImeGuard";
import type { GatewayView, UnifiedConversationSummary } from "../types/core";
import { IconSearch } from "./Icons";

interface CommandPaletteProps {
  open: boolean;
  conversations: UnifiedConversationSummary[];
  gateways: GatewayView[];
  theme: ThemeMode;
  renderMode: RenderMode;
  supportsLiquidGlass: boolean;
  onSelectTheme: (theme: ThemeMode) => void;
  onToggleRenderMode: () => void;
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
  theme,
  renderMode,
  supportsLiquidGlass,
  onSelectTheme,
  onToggleRenderMode,
  onClose,
  onOpenConversation,
  onOpenGateways,
  onOpenNewGroup,
  onOpenNewChat,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const ime = useImeGuard();
  const dismiss = useModalDismiss(open, onClose);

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
      {
        id: "theme:light",
        label: "Switch Theme: Light",
        hint: theme === "light" ? "Active" : "Theme",
        run: () => {
          onSelectTheme("light");
          onClose();
        },
      },
      {
        id: "theme:dark",
        label: "Switch Theme: Dark",
        hint: theme === "dark" ? "Active" : "Theme",
        run: () => {
          onSelectTheme("dark");
          onClose();
        },
      },
      {
        id: "theme:black",
        label: "Switch Theme: Black (OLED)",
        hint: theme === "black" ? "Active" : "Theme",
        run: () => {
          onSelectTheme("black");
          onClose();
        },
      },
      ...(supportsLiquidGlass
        ? [
            {
              id: "render:liquid-glass",
              label:
                renderMode === "native"
                  ? "Disable Native Liquid Glass Mode"
                  : "Enable Native Liquid Glass Mode",
              hint: renderMode === "native" ? "On" : "Off",
              run: () => {
                onToggleRenderMode();
                onClose();
              },
            },
          ]
        : []),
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
      (r) =>
        r.label.toLowerCase().includes(q) ||
        r.hint.toLowerCase().includes(q) ||
        (r.badge ?? "").toLowerCase().includes(q),
    );
  }, [
    query,
    conversations,
    gateways,
    theme,
    renderMode,
    supportsLiquidGlass,
    onSelectTheme,
    onToggleRenderMode,
    onClose,
    onOpenConversation,
    onOpenGateways,
    onOpenNewGroup,
    onOpenNewChat,
  ]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIdx(0);
    }
  }, [open]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query]);

  useEffect(() => {
    itemRefs.current[selectedIdx]?.scrollIntoView?.({ block: "nearest" });
  }, [selectedIdx]);

  if (!open) return null;

  const handleKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (ime.isImeKeyEvent(e)) return;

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
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
      onMouseDown={dismiss.onBackdropMouseDown}
      onClick={dismiss.onBackdropClick}
    >
      <div
        className="palette-dialog"
        data-glass-island="palette"
        data-glass-layer="3"
        data-glass-variant="overlay"
      >
        <div className="palette-search-row">
          <IconSearch size={16} className="palette-search-icon" />
          <input
            autoFocus
            aria-label="Command palette search"
            className="palette-search-input"
            placeholder="Jump to conversation, theme, or gateway action..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleKeyDown}
            {...ime.compositionProps}
          />
          <span className="palette-kbd">ESC</span>
        </div>

        <div className="palette-list" role="listbox" aria-label="Command results">
          {items.map((item, idx) => (
            <button
              key={item.id}
              ref={(el) => {
                itemRefs.current[idx] = el;
              }}
              type="button"
              role="option"
              aria-selected={idx === selectedIdx}
              className={idx === selectedIdx ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => setSelectedIdx(idx)}
              onClick={item.run}
            >
              <span className="palette-item-label">{item.label}</span>
              <span className="palette-item-meta">
                {item.badge && <span className="badge">{item.badge}</span>}
                <span className="pane-subtitle palette-item-hint">{item.hint}</span>
              </span>
            </button>
          ))}
          {items.length === 0 && (
            <div style={{ padding: "18px 12px", textAlign: "center" }}>
              <span className="pane-subtitle">No matching conversations or commands.</span>
            </div>
          )}
        </div>

        <div className="palette-footer">
          <span>↑↓ Navigate · ↵ Open</span>
          <span>Click outside or Esc to close</span>
        </div>
      </div>
    </div>
  );
}
