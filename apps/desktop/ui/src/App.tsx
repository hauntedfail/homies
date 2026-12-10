import { useCallback, useEffect, useState } from "react";
import { ChatTimeline } from "./components/ChatTimeline";
import { CommandPalette } from "./components/CommandPalette";
import { ConversationSidebar } from "./components/ConversationSidebar";
import { GatewayManagerModal } from "./components/GatewayManagerModal";
import { GatewayRail } from "./components/GatewayRail";
import { InspectorPane } from "./components/InspectorPane";
import { LockScreen } from "./components/LockScreen";
import { NewChatModal } from "./components/NewChatModal";
import { NewGroupModal } from "./components/NewGroupModal";
import { useGlassIslands } from "./hooks/useGlassIslands";
import { useThemeAndRenderMode } from "./hooks/useThemeAndRenderMode";
import type { CoreBridge } from "./ipc/bridge";
import { useHomiesStore } from "./state/useHomiesStore";
import type { CoreCommand } from "./types/core";

interface AppProps {
  bridge?: CoreBridge;
  floatingConversationId?: string | null;
}

function parseFloatingConversationId(): string | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  if (params.get("window") !== "chat") return null;
  return params.get("convId") ?? params.get("chatId");
}

export function App({ bridge, floatingConversationId }: AppProps) {
  const store = useHomiesStore(bridge);
  const detachedConvId =
    floatingConversationId !== undefined
      ? floatingConversationId
      : parseFloatingConversationId();
  const isFloatingWindow = detachedConvId !== null;
  const [alwaysOnTop, setAlwaysOnTop] = useState(false);

  const {
    theme,
    setTheme,
    cycleTheme,
    renderMode,
    toggleRenderMode,
    supportsLiquidGlass,
    glassEnvKey,
  } = useThemeAndRenderMode(store.bridge);

  const {
    snapshot,
    scopeFilter,
    setScopeFilter,
    gatewayFilterId,
    setGatewayFilterId,
    inspectorOpen,
    setInspectorOpen,
    gatewayManagerOpen,
    setGatewayManagerOpen,
    newGroupOpen,
    setNewGroupOpen,
    newChatOpen,
    setNewChatOpen,
    paletteOpen,
    setPaletteOpen,
    searchOpen,
    setSearchOpen,
    replyTarget,
    setReplyTarget,
  } = store;
  const submit = store.dispatch;

  const dispatch = useCallback(
    async (command: CoreCommand) => {
      await submit(command);
    },
    [submit],
  );

  const shellActive = Boolean(snapshot) && !snapshot?.locked;
  const targetConvId = isFloatingWindow
    ? detachedConvId
    : (snapshot?.open_conversation_id ?? null);
  const openConversation =
    snapshot?.conversations.find((c) => c.id === targetConvId) ?? null;
  const showInspector = Boolean(openConversation) && inspectorOpen;
  const modalOpen = gatewayManagerOpen || newGroupOpen || newChatOpen;

  const layoutKey = `${shellActive ? "1" : "0"}:${isFloatingWindow ? "float" : "main"}:${showInspector ? "split" : "std"}:${paletteOpen ? "pal" : ""}:${modalOpen ? "mod" : ""}`;
  useGlassIslands(store.bridge, theme, renderMode, layoutKey, glassEnvKey);

  useEffect(() => {
    if (!shellActive || detachedConvId === null) return;
    if (snapshot?.open_conversation_id !== detachedConvId) {
      void dispatch({ command: "open_conversation", conversation_id: detachedConvId });
    }
  }, [shellActive, detachedConvId, snapshot?.open_conversation_id, dispatch]);

  useEffect(() => {
    if (!shellActive) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      const key = e.key.toLowerCase();
      if (mod && key === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (mod && key === "f") {
        e.preventDefault();
        setSearchOpen(true);
      } else if (mod && key === "i" && !isFloatingWindow) {
        e.preventDefault();
        setInspectorOpen((v) => !v);
      } else if (mod && key === "n" && e.shiftKey && !isFloatingWindow) {
        e.preventDefault();
        setNewGroupOpen(true);
      } else if (mod && key === "n" && !isFloatingWindow) {
        e.preventDefault();
        setNewChatOpen(true);
      } else if (e.key === "Escape") {
        if (paletteOpen) setPaletteOpen(false);
        else if (gatewayManagerOpen) setGatewayManagerOpen(false);
        else if (newGroupOpen) setNewGroupOpen(false);
        else if (newChatOpen) setNewChatOpen(false);
        else if (searchOpen) setSearchOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    shellActive,
    isFloatingWindow,
    paletteOpen,
    gatewayManagerOpen,
    newGroupOpen,
    newChatOpen,
    searchOpen,
    setPaletteOpen,
    setSearchOpen,
    setInspectorOpen,
    setGatewayManagerOpen,
    setNewGroupOpen,
    setNewChatOpen,
  ]);

  if (!snapshot) {
    return (
      <main className="gate-screen" aria-label="Loading Homies">
        {store.bannerError ? (
          <div className="banner-alert" role="alert">
            <span>Engine unavailable: {store.bannerError}</span>
          </div>
        ) : (
          <span className="pane-subtitle">Loading encrypted local index...</span>
        )}
      </main>
    );
  }

  if (snapshot.locked) {
    return <LockScreen onDispatch={dispatch} />;
  }

  const handlePopOut = (conversationId: string, title: string) => {
    void store.openChatWindow(conversationId, title);
  };

  const handleToggleAlwaysOnTop = () => {
    const next = !alwaysOnTop;
    setAlwaysOnTop(next);
    void store.setWindowAlwaysOnTop(next);
  };

  if (isFloatingWindow) {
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
          onSetReplyTarget={setReplyTarget}
          searchOpen={searchOpen}
          paletteOpen={false}
          modalOpen={false}
          onOpenSearch={() => setSearchOpen(true)}
          onCloseSearch={() => setSearchOpen(false)}
          inspectorOpen={false}
          onToggleInspector={() => {}}
          bannerError={store.bannerError}
          onDismissError={store.dismissError}
          isFloatingWindow
          alwaysOnTop={alwaysOnTop}
          onToggleAlwaysOnTop={handleToggleAlwaysOnTop}
          onFocusMainWindow={() => void store.focusMainWindow()}
          onDispatch={dispatch}
        />
      </div>
    );
  }

  return (
    <div className="homies-root">
      {snapshot.salvaged_from_corruption && (
        <div className="banner-alert banner-warn" role="status">
          <span>
            The local encrypted index was damaged and has been salvaged. Cached state will refresh
            from connected gateways.
          </span>
        </div>
      )}

      <div className={showInspector ? "homies-shell mode-split" : "homies-shell"}>
        <div className="rail-column">
          <div
            className="window-controls-island"
            data-glass-island="window-controls"
            data-glass-layer="1"
            data-glass-variant="window-controls"
            data-glass-interactive="false"
            data-tauri-drag-region
          />
          <GatewayRail
          gateways={snapshot.gateways}
          scopeFilter={scopeFilter}
          gatewayFilterId={gatewayFilterId}
          health={snapshot.health}
          theme={theme}
          renderMode={renderMode}
          supportsLiquidGlass={supportsLiquidGlass}
          onCycleTheme={cycleTheme}
          onToggleRenderMode={toggleRenderMode}
          onSelectScope={setScopeFilter}
          onSelectGatewayFilter={setGatewayFilterId}
          onOpenGateways={() => setGatewayManagerOpen(true)}
          onOpenNewGroup={() => setNewGroupOpen(true)}
          onDispatch={dispatch}
        />
        </div>

        <ConversationSidebar
          conversations={snapshot.conversations}
          gateways={snapshot.gateways}
          scopeFilter={scopeFilter}
          gatewayFilterId={gatewayFilterId}
          openConversationId={openConversation?.id ?? null}
          onClearGatewayFilter={() => setGatewayFilterId(null)}
          onOpenPalette={() => setPaletteOpen(true)}
          onOpenNewChat={() => setNewChatOpen(true)}
          onOpenNewGroup={() => setNewGroupOpen(true)}
          onPopOutChat={handlePopOut}
          onDispatch={dispatch}
        />

        <ChatTimeline
          conversation={openConversation}
          gateways={snapshot.gateways}
          messages={snapshot.open_messages}
          hasMoreHistory={snapshot.open_has_more}
          streamingThinking={snapshot.open_streaming_thinking}
          streamingText={snapshot.open_streaming_text}
          toolEvents={snapshot.open_tool_events}
          waitingItems={snapshot.waiting_items}
          replyTarget={replyTarget}
          onSetReplyTarget={setReplyTarget}
          searchOpen={searchOpen}
          paletteOpen={paletteOpen}
          modalOpen={modalOpen}
          onOpenSearch={() => setSearchOpen(true)}
          onCloseSearch={() => setSearchOpen(false)}
          inspectorOpen={inspectorOpen}
          onToggleInspector={() => setInspectorOpen((v) => !v)}
          bannerError={store.bannerError}
          onDismissError={store.dismissError}
          onPopOutChat={handlePopOut}
          onDispatch={dispatch}
        />

        {showInspector && (
          <InspectorPane
            conversation={openConversation}
            gateways={snapshot.gateways}
            subagents={snapshot.open_subagents}
            subagentTail={store.subagentTail}
            waitingItems={snapshot.waiting_items}
            onClose={() => setInspectorOpen(false)}
            onDispatch={dispatch}
          />
        )}
      </div>

      <GatewayManagerModal
        open={gatewayManagerOpen}
        gateways={snapshot.gateways}
        onClose={() => setGatewayManagerOpen(false)}
        onDispatch={dispatch}
      />

      <NewGroupModal
        open={newGroupOpen}
        gateways={snapshot.gateways}
        progress={snapshot.group_creation}
        onClose={() => setNewGroupOpen(false)}
        onDispatch={dispatch}
      />

      <NewChatModal
        open={newChatOpen}
        gateways={snapshot.gateways}
        onClose={() => setNewChatOpen(false)}
        onDispatch={dispatch}
      />

      <CommandPalette
        open={paletteOpen}
        conversations={snapshot.conversations}
        gateways={snapshot.gateways}
        theme={theme}
        renderMode={renderMode}
        supportsLiquidGlass={supportsLiquidGlass}
        onSelectTheme={setTheme}
        onToggleRenderMode={toggleRenderMode}
        onClose={() => setPaletteOpen(false)}
        onOpenConversation={(id) =>
          void dispatch({ command: "open_conversation", conversation_id: id })
        }
        onOpenGateways={() => setGatewayManagerOpen(true)}
        onOpenNewGroup={() => setNewGroupOpen(true)}
        onOpenNewChat={() => setNewChatOpen(true)}
      />
    </div>
  );
}
