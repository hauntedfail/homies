import type {
  CoreCommand,
  GatewayView,
  UnifiedConversationSummary,
} from "../types/core";
import { isConversationCallCompatible, resolveConversationAvatar } from "../utils/avatars";
import { IconActivity, IconPhone } from "./ActionIcons";
import { Avatar } from "./Avatar";
import {
  IconHomeWindow,
  IconPanelRight,
  IconPin,
  IconPopOut,
  IconSearch,
} from "./Icons";
import { WorkingIndicator } from "./WorkingIndicator";

interface TimelineHeaderProps {
  conversation: UnifiedConversationSummary | null;
  gateways: GatewayView[];
  searchOpen: boolean;
  inspectorOpen: boolean;
  isFloatingWindow: boolean;
  alwaysOnTop: boolean;
  activityCount: number;
  onOpenSearch: () => void;
  onCloseSearch: () => void;
  onToggleInspector: () => void;
  onOpenActivity?: () => void;
  onStartCall?: (conversation: UnifiedConversationSummary) => void;
  onToggleAlwaysOnTop?: () => void;
  onFocusMainWindow?: () => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function TimelineHeader({
  conversation,
  gateways,
  searchOpen,
  inspectorOpen,
  isFloatingWindow,
  alwaysOnTop,
  activityCount,
  onOpenSearch,
  onCloseSearch,
  onToggleInspector,
  onOpenActivity,
  onStartCall,
  onToggleAlwaysOnTop,
  onFocusMainWindow,
  onPopOutChat,
  onDispatch,
}: TimelineHeaderProps) {
  const convAvatar = conversation ? resolveConversationAvatar(conversation, gateways) : null;
  const callCompatible = isConversationCallCompatible(conversation, gateways);

  return (
    <header className="timeline-header" data-testid="timeline-header">
      <div className="row" style={{ gap: 10, minWidth: 0, flex: 1 }}>
        {conversation && convAvatar && (
          <Avatar
            src={convAvatar.src}
            name={convAvatar.name}
            seed={convAvatar.seed}
            size="sm"
            variant={convAvatar.isGroup ? "group" : "circle"}
            memberAvatars={convAvatar.memberAvatars}
            presence={
              convAvatar.isGroup
                ? "none"
                : conversation.working
                  ? "working"
                  : conversation.blocked
                    ? "waiting"
                    : "online"
            }
            ariaLabel={
              convAvatar.isGroup
                ? `${conversation.title} group avatar`
                : `${conversation.title} avatar`
            }
          />
        )}
        <div className="stack" style={{ gap: 2, minWidth: 0, flex: 1 }}>
          <div className="row" style={{ gap: 8, minWidth: 0 }}>
            <h1 className="pane-title">
              {conversation ? conversation.title : "Homies Conduit Console"}
            </h1>
            {conversation?.transport === "host_rpc" && (
              <span className="status-tag ok">HOST RPC</span>
            )}
            {conversation?.transport === "member_copy" && (
              <span className="status-tag accent">BRIDGE COPY</span>
            )}
            {conversation && (conversation.working || conversation.blocked) && (
              <WorkingIndicator
                compact
                working={conversation.working}
                blocked={conversation.blocked}
                label={conversation.live_status_label}
              />
            )}
          </div>
          {conversation && (
            <span className="meta-text">
              {conversation.kind === "group"
                ? `${conversation.member_count} members across ${conversation.gateway_labels.join(" + ")}`
                : `${conversation.gateway_labels[0] ?? conversation.gateway_id} · ${conversation.profile ?? "default"}`}
            </span>
          )}
        </div>
      </div>

      <div className="row" style={{ gap: 4 }}>
        {conversation && (
          <>
            {onStartCall && (
              <button
                type="button"
                className="icon-btn"
                disabled={!callCompatible}
                title={
                  callCompatible
                    ? "Start call"
                    : "Calls require a connected gateway with the Conduit plugin enabled"
                }
                aria-label="Start call"
                onClick={() => onStartCall(conversation)}
              >
                <IconPhone size={15} />
              </button>
            )}
            <button
              type="button"
              className="icon-btn"
              title={conversation.is_pinned ? "Unpin conversation" : "Pin conversation"}
              aria-label="Pin conversation"
              onClick={() =>
                void onDispatch({
                  command: "toggle_pin_conversation",
                  conversation_id: conversation.id,
                  is_pinned: !conversation.is_pinned,
                })
              }
            >
              <IconPin size={15} />
            </button>
            <button
              type="button"
              className={searchOpen ? "icon-btn active" : "icon-btn"}
              title="Search in conversation (Cmd+F)"
              aria-label="Search in conversation"
              onClick={searchOpen ? onCloseSearch : onOpenSearch}
            >
              <IconSearch size={15} />
            </button>
            {!isFloatingWindow && onOpenActivity && (
              <button
                type="button"
                className="icon-btn activity-trigger-btn"
                title="Open background activity"
                aria-label="Open activity"
                onClick={onOpenActivity}
              >
                <IconActivity size={15} />
                {activityCount > 0 && (
                  <span className="header-mini-count" aria-hidden="true">
                    {activityCount}
                  </span>
                )}
              </button>
            )}
            {!isFloatingWindow && onPopOutChat && (
              <button
                type="button"
                className="icon-btn"
                title="Pop out floating window"
                aria-label="Pop out window"
                onClick={() => onPopOutChat(conversation.id, conversation.title)}
              >
                <IconPopOut size={15} />
              </button>
            )}
            {!isFloatingWindow && (
              <button
                type="button"
                className={inspectorOpen ? "icon-btn active" : "icon-btn"}
                title="Toggle inspector"
                aria-label="Toggle inspector"
                onClick={onToggleInspector}
              >
                <IconPanelRight size={15} />
              </button>
            )}
          </>
        )}

        {isFloatingWindow && (
          <>
            {onToggleAlwaysOnTop && (
              <button
                type="button"
                className={alwaysOnTop ? "btn btn-accent" : "btn"}
                onClick={onToggleAlwaysOnTop}
              >
                {alwaysOnTop ? "Pinned Top" : "Pin Top"}
              </button>
            )}
            {onFocusMainWindow && (
              <button
                type="button"
                className="icon-btn"
                title="Focus main window"
                aria-label="Focus main window"
                onClick={onFocusMainWindow}
              >
                <IconHomeWindow size={15} />
              </button>
            )}
          </>
        )}
      </div>
    </header>
  );
}
