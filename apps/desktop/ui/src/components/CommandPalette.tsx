import { useMemo, useState, type KeyboardEvent } from "react";
import type { Dispatch } from "../state/planes";
import { useImeGuard } from "../state/useImeGuard";
import type {
  AgentSessionView,
  ChatSummary,
  DualPlaneHealth,
  PlaneMode,
  TopicView,
} from "../types/core";

export interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  chats: ChatSummary[];
  openChat?: ChatSummary | null;
  topicsByChat: Record<string, TopicView[]>;
  agents: AgentSessionView[];
  health: DualPlaneHealth;
  onOpenChat: (chatId: number) => void;
  onPopOutChat?: (chatId: number, title: string) => void;
  onOpenTopic: (chatId: number, threadId: number) => void;
  onSelectAgent: (agentId: string) => void;
  onSelectPlane: (mode: PlaneMode) => void;
  onOpenProxy: () => void;
  onDispatch: Dispatch;
}

interface PaletteItem {
  id: string;
  group: string;
  label: string;
  hint?: string;
  keepOpen?: boolean;
  run: () => void;
}

type PaletteMode = "root" | "secret-peer";

function matchesQuery(item: PaletteItem, query: string): boolean {
  const haystack = `${item.group} ${item.label} ${item.hint ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((token) => haystack.includes(token));
}

function PaletteBody(props: CommandPaletteProps) {
  const { onClose, chats, topicsByChat, agents, health, onDispatch } = props;
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const [mode, setMode] = useState<PaletteMode>("root");
  const ime = useImeGuard();

  const items = useMemo<PaletteItem[]>(() => {
    if (mode === "secret-peer") {
      return chats
        .filter((c) => c.chat_type.kind === "private" && !c.view_as_topics)
        .map((c) => ({
          id: `secret-peer-${c.id}`,
          group: "Secret Chat",
          label: `Start Secret Chat with ${c.title}`,
          hint: "End-to-end encrypted, single device",
          run: () => {
            if (c.chat_type.kind === "private") {
              void onDispatch({ command: "create_secret_chat", user_id: c.chat_type.user_id });
            }
          },
        }));
    }

    const commands: PaletteItem[] = [
      ...(props.openChat && props.onPopOutChat
        ? [
            {
              id: "cmd-popout-chat",
              group: "Window",
              label: `Pop Out Active Chat: ${props.openChat.title}`,
              hint: "Separate window",
              run: () => props.onPopOutChat?.(props.openChat!.id, props.openChat!.title),
            },
          ]
        : []),
      {
        id: "cmd-new-secret",
        group: "Command",
        label: "New Secret Chat",
        hint: "Pick a peer",
        keepOpen: true,
        run: () => {
          setMode("secret-peer");
          setQuery("");
          setIndex(0);
        },
      },
      {
        id: "cmd-kill-switch",
        group: "Command",
        label: "Toggle Kill-Switch",
        hint: health.kill_switch_enabled ? "Currently ON" : "Currently OFF",
        run: () =>
          void onDispatch({ command: "set_kill_switch", enabled: !health.kill_switch_enabled }),
      },
      {
        id: "cmd-proxy",
        group: "Command",
        label: "Configure Proxy",
        hint: health.proxy_active ? "Proxy active" : "Direct mode",
        run: () => props.onOpenProxy(),
      },
      {
        id: "cmd-lock",
        group: "Command",
        label: "Lock App",
        hint: "Wipes vaulted Secret Chat media",
        run: () => void onDispatch({ command: "lock_app" }),
      },
      ...(["telegram", "hermes", "split"] as PlaneMode[]).map((plane) => ({
        id: `cmd-plane-${plane}`,
        group: "Command",
        label: `Switch Plane: ${plane.charAt(0).toUpperCase()}${plane.slice(1)}`,
        run: () => props.onSelectPlane(plane),
      })),
    ];

    const chatItems: PaletteItem[] = chats.map((c) => ({
      id: `chat-${c.id}`,
      group: c.is_secret ? "Secret Chat" : "Chat",
      label: c.is_secret ? `[E2EE] ${c.title}` : c.title,
      hint: c.unread_count > 0 ? `${c.unread_count} unread` : undefined,
      run: () => props.onOpenChat(c.id),
    }));

    const topicItems: PaletteItem[] = chats.flatMap((c) =>
      (topicsByChat[String(c.id)] ?? [])
        .filter((t) => !t.is_deleted)
        .map((t) => ({
          id: `topic-${c.id}-${t.message_thread_id}`,
          group: "Topic",
          label: `${c.title} / ${t.name}`,
          hint: t.is_closed ? "Closed" : undefined,
          run: () => props.onOpenTopic(c.id, t.message_thread_id),
        })),
    );

    const agentItems: PaletteItem[] = agents.map((a) => ({
      id: `agent-${a.agent_id}`,
      group: "Agent",
      label: a.display_name,
      hint: a.connected ? "Live" : "Offline",
      run: () => props.onSelectAgent(a.agent_id),
    }));

    return [...commands, ...chatItems, ...topicItems, ...agentItems];
  }, [mode, chats, topicsByChat, agents, health, onDispatch, props]);

  const filtered = items.filter((item) => matchesQuery(item, query));
  const activeIndex = filtered.length === 0 ? -1 : Math.min(index, filtered.length - 1);

  const execute = (item: PaletteItem) => {
    item.run();
    if (!item.keepOpen) onClose();
  };

  const handleKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (ime.isImeKeyEvent(e)) return;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setIndex(filtered.length === 0 ? 0 : (activeIndex + 1) % filtered.length);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setIndex(filtered.length === 0 ? 0 : (activeIndex - 1 + filtered.length) % filtered.length);
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (activeIndex >= 0) execute(filtered[activeIndex]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (mode === "secret-peer") {
        setMode("root");
        setQuery("");
        setIndex(0);
      } else {
        onClose();
      }
    }
  };

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal-card">
        <input
          autoFocus
          aria-label="Palette filter"
          className="input"
          placeholder={
            mode === "secret-peer"
              ? "Pick a peer for the new Secret Chat..."
              : "Jump to a chat, topic, agent, or command..."
          }
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setIndex(0);
          }}
          {...ime.compositionProps}
          onKeyDown={handleKeyDown}
        />
        <div className="palette-list" role="listbox" aria-label="Palette results">
          {filtered.map((item, i) => (
            <button
              key={item.id}
              type="button"
              role="option"
              aria-selected={i === activeIndex}
              className={i === activeIndex ? "palette-item selected" : "palette-item"}
              onMouseEnter={() => setIndex(i)}
              onClick={() => execute(item)}
            >
              <span className="row palette-item-main">
                <span className="badge">{item.group}</span>
                <span className="palette-item-label">{item.label}</span>
              </span>
              {item.hint && <span className="pane-subtitle palette-item-hint">{item.hint}</span>}
            </button>
          ))}
          {filtered.length === 0 && <span className="pane-subtitle">No matching results.</span>}
        </div>
        <span className="pane-subtitle">Up/Down to move, Enter to run, Esc to close</span>
      </div>
    </div>
  );
}

export function CommandPalette(props: CommandPaletteProps) {
  if (!props.open) return null;
  return <PaletteBody {...props} />;
}
