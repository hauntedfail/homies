import type {
  ActiveCall,
  AppStateSnapshot,
  CoreCommand,
  IncomingCall,
  OutgoingCall,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import { CallHud } from "./CallHud";
import { CallSheet } from "./CallSheet";
import { ChatTimeline } from "./ChatTimeline";

interface FloatingChatWindowProps {
  snapshot: AppStateSnapshot;
  targetConvId: string;
  openConversation: UnifiedConversationSummary | null;
  replyTarget: UnifiedMessage | null;
  reasoningExpandedById: Record<string, boolean>;
  searchOpen: boolean;
  alwaysOnTop: boolean;
  bannerError: string | null;
  activeCall: ActiveCall | null;
  outgoingCall: OutgoingCall | null;
  incomingCall: IncomingCall | null;
  onToggleReasoning: (id: string, defaultOpen?: boolean) => void;
  onSetReplyTarget: (msg: UnifiedMessage | null) => void;
  onOpenSearch: () => void;
  onCloseSearch: () => void;
  onStartCall: (conv: UnifiedConversationSummary) => void;
  onDismissError: () => void;
  onToggleAlwaysOnTop: () => void;
  onFocusMainWindow: () => void;
  onToggleMute: () => void;
  onToggleSpeaker: () => void;
  onEndCall: () => void;
  onCancelOutgoing: () => void;
  onAcceptCall: () => void;
  onDeclineCall: () => void;
  onDispatch: (command: CoreCommand) => Promise<void>;
}

export function FloatingChatWindow({
  snapshot,
  targetConvId,
  openConversation,
  replyTarget,
  reasoningExpandedById,
  searchOpen,
  alwaysOnTop,
  bannerError,
  activeCall,
  outgoingCall,
  incomingCall,
  onToggleReasoning,
  onSetReplyTarget,
  onOpenSearch,
  onCloseSearch,
  onStartCall,
  onDismissError,
  onToggleAlwaysOnTop,
  onFocusMainWindow,
  onToggleMute,
  onToggleSpeaker,
  onEndCall,
  onCancelOutgoing,
  onAcceptCall,
  onDeclineCall,
  onDispatch,
}: FloatingChatWindowProps) {
  return (
    <div className="floating-chat-shell" data-testid="floating-chat-window">
      <div
        className="window-controls-island"
        data-glass-island="window-controls"
        data-glass-layer="1"
        data-glass-variant="window-controls"
        data-glass-interactive="false"
        data-tauri-drag-region
      />
      <ChatTimeline
        conversation={openConversation}
        gateways={snapshot.gateways}
        messages={
          snapshot.open_conversation_id === targetConvId ? snapshot.open_messages : []
        }
        hasMoreHistory={snapshot.open_has_more}
        streamingThinking={snapshot.open_streaming_thinking}
        streamingText={snapshot.open_streaming_text}
        toolEvents={snapshot.open_tool_events}
        waitingItems={snapshot.waiting_items}
        replyTarget={replyTarget}
        reasoningExpandedById={reasoningExpandedById}
        onToggleReasoning={onToggleReasoning}
        onSetReplyTarget={onSetReplyTarget}
        searchOpen={searchOpen}
        paletteOpen={false}
        modalOpen={Boolean(incomingCall)}
        onOpenSearch={onOpenSearch}
        onCloseSearch={onCloseSearch}
        inspectorOpen={false}
        onToggleInspector={() => {}}
        onStartCall={onStartCall}
        bannerError={bannerError}
        onDismissError={onDismissError}
        isFloatingWindow
        alwaysOnTop={alwaysOnTop}
        onToggleAlwaysOnTop={onToggleAlwaysOnTop}
        onFocusMainWindow={onFocusMainWindow}
        onDispatch={onDispatch}
      />
      <CallHud
        call={activeCall}
        outgoingCall={outgoingCall}
        onToggleMute={onToggleMute}
        onToggleSpeaker={onToggleSpeaker}
        onEnd={onEndCall}
        onCancelOutgoing={onCancelOutgoing}
      />
      <CallSheet
        call={incomingCall}
        onAccept={onAcceptCall}
        onDecline={onDeclineCall}
      />
    </div>
  );
}
