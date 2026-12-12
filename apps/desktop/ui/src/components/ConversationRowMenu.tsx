import type { CoreCommand, UnifiedConversationSummary } from "../types/core";

interface ConversationRowMenuProps {
  conv: UnifiedConversationSummary;
  callCompatible: boolean;
  onStartCall?: (conversation: UnifiedConversationSummary) => void;
  onPopOutChat?: (conversationId: string, title: string) => void;
  onCloseMenu: () => void;
  onStartRename: (conv: UnifiedConversationSummary) => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function ConversationRowMenu({
  conv,
  callCompatible,
  onStartCall,
  onPopOutChat,
  onCloseMenu,
  onStartRename,
  onDispatch,
}: ConversationRowMenuProps) {
  return (
    <div
      className="row-context-menu"
      role="menu"
      aria-label={`Actions for ${conv.title || "New chat"}`}
      data-glass-island={`row-menu-${conv.id}`}
      data-glass-layer="3"
      data-glass-variant="overlay"
      onMouseDown={(e) => e.stopPropagation()}
    >
      {onStartCall && (
        <button
          type="button"
          role="menuitem"
          className="row-context-item"
          disabled={!callCompatible}
          onClick={() => {
            onCloseMenu();
            onStartCall(conv);
          }}
        >
          Call
        </button>
      )}
      {onPopOutChat && (
        <button
          type="button"
          role="menuitem"
          className="row-context-item"
          onClick={() => {
            onCloseMenu();
            onPopOutChat(conv.id, conv.title);
          }}
        >
          Pop out window
        </button>
      )}
      <button
        type="button"
        role="menuitem"
        className="row-context-item"
        onClick={() => {
          onCloseMenu();
          void onDispatch({
            command: "toggle_pin_conversation",
            conversation_id: conv.id,
            is_pinned: !conv.is_pinned,
          });
        }}
      >
        {conv.is_pinned ? "Unpin" : "Pin"}
      </button>
      <button
        type="button"
        role="menuitem"
        className="row-context-item"
        disabled={conv.kind !== "group" || !conv.room_id}
        title={
          conv.kind === "group"
            ? "Rename group"
            : "Gateway session rename is not supported for direct sessions yet"
        }
        onClick={() => {
          onCloseMenu();
          onStartRename(conv);
        }}
      >
        Rename
      </button>
      <button
        type="button"
        role="menuitem"
        className="row-context-item"
        onClick={() => {
          onCloseMenu();
          void onDispatch({
            command: "toggle_archive_conversation",
            conversation_id: conv.id,
            is_archived: !conv.is_archived,
          });
        }}
      >
        {conv.is_archived ? "Unarchive" : "Archive"}
      </button>
    </div>
  );
}
