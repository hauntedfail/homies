import { useState } from "react";
import type {
  CoreCommand,
  GatewayView,
  ScopeFilter,
  UnifiedConversationSummary,
} from "../types/core";
import { IconPin, IconPlus, IconPopOut, IconSearch, IconUsers } from "./Icons";

interface ConversationSidebarProps {
  conversations: UnifiedConversationSummary[];
  gateways: GatewayView[];
  scopeFilter: ScopeFilter;
  gatewayFilterId: string | null;
  openConversationId: string | null;
  onClearGatewayFilter: () => void;
  onOpenPalette: () => void;
  onOpenNewChat: () => void;
  onOpenNewGroup: () => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

function avatarHueClass(id: string): string {
  let hash = 0;
  for (let i = 0; i < id.length; i++) {
    hash = (hash * 31 + id.charCodeAt(i)) | 0;
  }
  return `hue-${Math.abs(hash) % 6}`;
}

function formatChatTime(unixSecs?: number | null): string {
  if (!unixSecs) return "";
  const date = new Date(unixSecs * 1000);
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function initials(title: string): string {
  const parts = title.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return `${parts[0][0]}${parts[1][0]}`.toUpperCase();
  return title.trim().slice(0, 2).toUpperCase() || "HM";
}

export function ConversationSidebar({
  conversations,
  gateways,
  scopeFilter,
  gatewayFilterId,
  openConversationId,
  onClearGatewayFilter,
  onOpenPalette,
  onOpenNewChat,
  onOpenNewGroup,
  onPopOutChat,
  onDispatch,
}: ConversationSidebarProps) {
  const [query, setQuery] = useState("");
  const needle = query.trim().toLowerCase();

  const filtered = conversations.filter((c) => {
    if (c.is_archived) return false;
    if (scopeFilter === "direct" && c.kind !== "direct") return false;
    if (scopeFilter === "groups" && c.kind !== "group") return false;
    if (scopeFilter === "needs" && c.waiting_count === 0) return false;
    if (gatewayFilterId && !c.participating_gateway_ids.includes(gatewayFilterId)) return false;
    if (!needle) return true;
    return (
      c.title.toLowerCase().includes(needle) ||
      c.gateway_labels.some((g) => g.toLowerCase().includes(needle)) ||
      (c.last_message_preview ?? "").toLowerCase().includes(needle)
    );
  });

  const activeFilterGw = gatewayFilterId
    ? gateways.find((g) => g.gateway_id === gatewayFilterId)
    : null;

  return (
    <aside
      className="pane-sidebar"
      aria-label="Conversations"
      data-glass-island="sidebar"
      data-glass-layer="1"
      data-glass-variant="sidebar"
    >
      <div className="pane-header">
        <div className="sidebar-search-bar">
          <div className="chat-search-wrap">
            <IconSearch size={14} className="chat-search-icon" />
            <input
              aria-label="Search conversations"
              className="input chat-search-input"
              placeholder="Search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          <button
            type="button"
            className="kbd-trigger"
            title="Command Palette (Cmd+K)"
            onClick={onOpenPalette}
          >
            ⌘K
          </button>
          <button
            type="button"
            className="icon-btn"
            title="New 1:1 Chat (Cmd+N)"
            aria-label="New 1:1 Chat"
            onClick={onOpenNewChat}
          >
            <IconPlus size={15} />
          </button>
          <button
            type="button"
            className="icon-btn"
            title="New Multiplayer Group (Cmd+Shift+N)"
            aria-label="New Group"
            onClick={onOpenNewGroup}
          >
            <IconUsers size={15} />
          </button>
        </div>
      </div>

      {activeFilterGw && (
        <div className="timeline-subbar">
          <span className="meta-text">Gateway: {activeFilterGw.display_name}</span>
          <button
            type="button"
            className="btn-subtle-action"
            onClick={onClearGatewayFilter}
          >
            Show All
          </button>
        </div>
      )}

      <div className="chat-list-scroll" role="list" data-glass-clip="true">
        {filtered.map((conv) => {
          const isActive = conv.id === openConversationId;
          const time = formatChatTime(conv.last_message_date);
          const metaLabel =
            conv.kind === "group"
              ? `${conv.gateway_labels.join(" · ")} · ${conv.member_count} bots`
              : conv.gateway_labels.join(" · ");

          return (
            <div key={conv.id} className="chat-row-shell" role="listitem">
              <button
                type="button"
                className={isActive ? "chat-row active" : "chat-row"}
                data-glass-island={isActive ? "active-chat-row" : undefined}
                data-glass-layer={isActive ? "2" : undefined}
                data-glass-variant="pill"
                data-glass-interactive={isActive ? "true" : undefined}
                onClick={() => void onDispatch({ command: "open_conversation", conversation_id: conv.id })}
              >
                <div className={`chat-avatar ${avatarHueClass(conv.id)}`}>
                  <span>{initials(conv.title)}</span>
                  {conv.kind === "group" && (
                    <span className="chat-avatar-lock" title="Multiplayer Group">
                      <IconUsers size={9} />
                    </span>
                  )}
                </div>

                <div className="chat-row-body">
                  <div className="chat-row-top">
                    <div className="chat-row-title-wrap">
                      {conv.is_pinned && <IconPin size={11} className="meta-text" />}
                      <span className="chat-row-title">{conv.title}</span>
                    </div>
                    <span className="chat-row-time">{time}</span>
                  </div>

                  <div className="chat-row-meta">
                    <span className="chat-row-gw">{metaLabel}</span>
                    {conv.live_status_label && (
                      <span className={conv.blocked ? "status-tag warn" : "status-tag ok"}>
                        {conv.live_status_label}
                      </span>
                    )}
                  </div>

                  <div className="chat-row-bottom">
                    <span className="chat-row-preview">
                      {conv.draft_text ? (
                        <>
                          <span className="chat-row-draft-prefix">Draft: </span>
                          {conv.draft_text}
                        </>
                      ) : (
                        conv.last_message_preview || "No messages yet"
                      )}
                    </span>
                    {conv.waiting_count > 0 && (
                      <span className="unread-pill" title="Needs attention">
                        {conv.waiting_count}
                      </span>
                    )}
                  </div>
                </div>
              </button>

              {onPopOutChat && (
                <button
                  type="button"
                  className="chat-row-popout"
                  title="Pop out into floating window"
                  aria-label={`Pop out ${conv.title}`}
                  onClick={(e) => {
                    e.stopPropagation();
                    onPopOutChat(conv.id, conv.title);
                  }}
                >
                  <IconPopOut size={13} />
                </button>
              )}
            </div>
          );
        })}

        {filtered.length === 0 && (
          <div className="stack" style={{ padding: "28px 14px", textAlign: "center" }}>
            <span className="pane-subtitle">No conversations match this filter.</span>
          </div>
        )}
      </div>
    </aside>
  );
}
