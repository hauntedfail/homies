import { useCallback, useEffect, useState } from "react";
import { AccountRail } from "./components/AccountRail";
import { AgentConsole } from "./components/AgentConsole";
import { AuthGate } from "./components/AuthGate";
import { ChatSidebar } from "./components/ChatSidebar";
import { ChatTimeline } from "./components/ChatTimeline";
import { CommandPalette } from "./components/CommandPalette";
import { LockScreen } from "./components/LockScreen";
import { MediaLightbox } from "./components/MediaLightbox";
import { ProxyModal } from "./components/ProxyModal";
import { SecretFingerprintModal } from "./components/SecretFingerprintModal";
import type { CoreBridge } from "./ipc/bridge";
import { useHomiesStore } from "./state/useHomiesStore";
import type { AuthorizationState, CoreCommand } from "./types/core";

interface AppProps {
  bridge?: CoreBridge;
  floatingChatId?: number | null;
}

const SIGNED_OUT: AuthorizationState = { state: "wait_phone_number" };

function parseFloatingChatIdFromUrl(): number | null {
  if (typeof window === "undefined") return null;
  const params = new URLSearchParams(window.location.search);
  if (params.get("window") !== "chat") return null;
  const raw = params.get("chatId");
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

export function App({ bridge, floatingChatId }: AppProps) {
  const store = useHomiesStore(bridge);
  const detachedChatId = floatingChatId !== undefined ? floatingChatId : parseFloatingChatIdFromUrl();
  const isFloatingWindow = detachedChatId !== null;
  const [alwaysOnTop, setAlwaysOnTop] = useState(false);
  const {
    snapshot,
    planeMode,
    setPlaneMode,
    setActiveTopic,
    setSelectedAgentId,
    setProxyModalOpen,
    setFingerprintSecretId,
    setPaletteOpen,
    setSearchOpen,
    paletteOpen,
    proxyModalOpen,
    fingerprintSecretId,
  } = store;
  const submit = store.dispatch;

  const dispatch = useCallback(
    async (command: CoreCommand) => {
      await submit(command);
    },
    [submit],
  );

  const activeAccount = snapshot?.accounts.find((a) => a.is_active) ?? null;
  const authState = activeAccount?.auth_state ?? SIGNED_OUT;
  const shellActive = Boolean(snapshot) && !snapshot?.locked && authState.state === "ready";

  const targetChatId = isFloatingWindow ? detachedChatId : (snapshot?.open_chat_id ?? null);
  const openChat = snapshot?.chats.find((c) => c.id === targetChatId) ?? null;
  const openChatId = openChat?.id ?? null;
  const openIsChannel = openChat?.chat_type.kind === "supergroup" && openChat.chat_type.is_channel;
  const openHasTopics = Boolean(openChat?.view_as_topics);
  const listKey = snapshot ? JSON.stringify(snapshot.selected_chat_list) : "";

  useEffect(() => {
    if (!shellActive || detachedChatId === null) return;
    if (snapshot?.open_chat_id !== detachedChatId) {
      void dispatch({ command: "open_chat", chat_id: detachedChatId });
    }
  }, [shellActive, detachedChatId, snapshot?.open_chat_id, dispatch]);

  useEffect(() => {
    if (shellActive) return;
    setPaletteOpen(false);
    setSearchOpen(false);
    setFingerprintSecretId(null);
  }, [shellActive, setPaletteOpen, setSearchOpen, setFingerprintSecretId]);

  useEffect(() => {
    if (!shellActive) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      const key = e.key.toLowerCase();
      if (mod && key === "k") {
        e.preventDefault();
        setPaletteOpen(true);
      } else if (mod && key === "f") {
        e.preventDefault();
        setSearchOpen(true);
      } else if (e.key === "Escape") {
        if (paletteOpen) setPaletteOpen(false);
        else if (fingerprintSecretId !== null) setFingerprintSecretId(null);
        else if (proxyModalOpen) setProxyModalOpen(false);
        else setSearchOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    shellActive,
    paletteOpen,
    proxyModalOpen,
    fingerprintSecretId,
    setPaletteOpen,
    setSearchOpen,
    setProxyModalOpen,
    setFingerprintSecretId,
  ]);

  useEffect(() => {
    if (!shellActive || !listKey) return;
    void dispatch({ command: "load_chats", chat_list: JSON.parse(listKey), limit: 50 });
  }, [shellActive, listKey, dispatch]);

  useEffect(() => {
    if (!shellActive || openChatId === null) return;
    if (openIsChannel) {
      void dispatch({ command: "load_sponsored_messages", chat_id: openChatId });
    }
    if (openHasTopics) {
      void dispatch({ command: "load_forum_topics", chat_id: openChatId, query: "", limit: 100 });
    }
  }, [shellActive, openChatId, openIsChannel, openHasTopics, dispatch]);

  if (!snapshot) {
    return (
      <main className="gate-screen" aria-label="Loading Homies">
        {store.telegramBannerError ? (
          <div className="banner-alert" role="alert">
            <span>Engine unavailable: {store.telegramBannerError}</span>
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

  const proxyModal = (
    <ProxyModal
      open={proxyModalOpen}
      health={snapshot.health}
      onClose={() => setProxyModalOpen(false)}
      onDispatch={dispatch}
    />
  );

  if (authState.state !== "ready") {
    return (
      <>
        <AuthGate
          authState={authState}
          health={snapshot.health}
          onDispatch={dispatch}
          onOpenProxy={() => setProxyModalOpen(true)}
        />
        {proxyModal}
      </>
    );
  }

  const degraded = openChat ? snapshot.degraded_bot_chats.includes(openChat.id) : false;
  const activeTopicId =
    openChat && openChat.view_as_topics && !degraded
      ? (store.activeTopicByChat[openChat.id] ?? 0)
      : 0;
  const secretId =
    openChat?.secret_chat_id ??
    (openChat?.chat_type.kind === "secret" ? openChat.chat_type.secret_chat_id : null);
  const secretChat =
    secretId === null || secretId === undefined
      ? null
      : (snapshot.secret_chats.find((s) => s.id === secretId) ?? null);

  const openChatFromPalette = (chatId: number) => {
    if (planeMode === "hermes") setPlaneMode("split");
    void dispatch({ command: "open_chat", chat_id: chatId });
  };

  const handlePopOutChat = (chatId: number, title: string) => {
    void store.openChatWindow(chatId, title);
  };

  const handleToggleAlwaysOnTop = () => {
    const next = !alwaysOnTop;
    setAlwaysOnTop(next);
    void store.setWindowAlwaysOnTop(next);
  };

  if (isFloatingWindow) {
    return (
      <div className="floating-chat-shell" data-testid="floating-chat-window">
        <ChatTimeline
          chat={openChat}
          messages={snapshot.open_chat_id === targetChatId ? snapshot.open_chat_messages : []}
          hasMoreHistory={snapshot.open_chat_has_more}
          oldestMessageId={snapshot.open_chat_oldest_message_id ?? null}
          secretChat={secretChat}
          activeTopicId={activeTopicId}
          draftStreams={snapshot.draft_streams}
          sponsoredMessages={
            openChat ? (snapshot.sponsored_messages[String(openChat.id)] ?? []) : []
          }
          mediaFiles={snapshot.media_files ?? {}}
          resolveMediaUrl={store.resolveMediaUrl}
          readSecretMedia={store.readSecretMedia}
          onOpenLightbox={store.setLightboxMedia}
          searchOpen={store.searchOpen}
          onCloseSearch={() => setSearchOpen(false)}
          onOpenSearch={() => setSearchOpen(true)}
          composerContext={store.composerContext}
          onSetComposerContext={store.setComposerContext}
          telegramError={store.telegramBannerError}
          onDismissTelegramError={store.dismissTelegramError}
          onInspectFingerprint={setFingerprintSecretId}
          isFloatingWindow
          alwaysOnTop={alwaysOnTop}
          onToggleAlwaysOnTop={handleToggleAlwaysOnTop}
          onFocusMainWindow={() => void store.focusMainWindow()}
          onDispatch={dispatch}
          onSubmitCommand={submit}
        />

        <SecretFingerprintModal
          secretChatId={fingerprintSecretId}
          fingerprint={
            fingerprintSecretId === null
              ? null
              : (snapshot.secret_fingerprints[String(fingerprintSecretId)] ?? null)
          }
          onClose={() => setFingerprintSecretId(null)}
        />

        <MediaLightbox media={store.lightboxMedia} onClose={() => store.setLightboxMedia(null)} />
      </div>
    );
  }

  return (
    <div className="homies-root">
      {snapshot.salvaged_from_corruption && (
        <div className="banner-alert banner-warn" role="status">
          <span>
            The local encrypted index was damaged and has been salvaged. Some cached history may
            reload from Telegram.
          </span>
        </div>
      )}

      <div className={`homies-shell mode-${planeMode}`}>
        <AccountRail
          accounts={snapshot.accounts}
          selectedList={snapshot.selected_chat_list}
          folders={snapshot.folders}
          planeMode={planeMode}
          health={snapshot.health}
          onSelectPlane={setPlaneMode}
          onOpenProxy={() => setProxyModalOpen(true)}
          onDispatch={dispatch}
        />

        {planeMode !== "hermes" && (
          <>
            <ChatSidebar
              chats={snapshot.chats}
              selectedList={snapshot.selected_chat_list}
              openChatId={openChatId}
              topicsByChat={snapshot.topics}
              activeTopicId={activeTopicId}
              degradedBotChats={snapshot.degraded_bot_chats}
              onSelectTopic={(chatId, threadId) =>
                setActiveTopic(chatId, activeTopicId === threadId ? 0 : threadId)
              }
              onOpenPalette={() => setPaletteOpen(true)}
              onPopOutChat={handlePopOutChat}
              onDispatch={dispatch}
            />
            <ChatTimeline
              chat={openChat}
              messages={snapshot.open_chat_messages}
              hasMoreHistory={snapshot.open_chat_has_more}
              oldestMessageId={snapshot.open_chat_oldest_message_id ?? null}
              secretChat={secretChat}
              activeTopicId={activeTopicId}
              draftStreams={snapshot.draft_streams}
              sponsoredMessages={
                openChat ? (snapshot.sponsored_messages[String(openChat.id)] ?? []) : []
              }
              mediaFiles={snapshot.media_files ?? {}}
              resolveMediaUrl={store.resolveMediaUrl}
              readSecretMedia={store.readSecretMedia}
              onOpenLightbox={store.setLightboxMedia}
              searchOpen={store.searchOpen}
              onCloseSearch={() => setSearchOpen(false)}
              onOpenSearch={() => setSearchOpen(true)}
              composerContext={store.composerContext}
              onSetComposerContext={store.setComposerContext}
              telegramError={store.telegramBannerError}
              onDismissTelegramError={store.dismissTelegramError}
              onInspectFingerprint={setFingerprintSecretId}
              onPopOutChat={handlePopOutChat}
              onDispatch={dispatch}
              onSubmitCommand={submit}
            />
          </>
        )}

        {planeMode !== "telegram" && (
          <AgentConsole
            agents={snapshot.agents}
            selectedAgentId={store.selectedAgentId}
            onSelectAgent={setSelectedAgentId}
            planeError={store.agentBannerError}
            onDismissPlaneError={store.dismissAgentError}
            subagentTail={store.subagentTail}
            onDispatch={dispatch}
            onSubmitCommand={submit}
          />
        )}
      </div>

      {proxyModal}

      <SecretFingerprintModal
        secretChatId={fingerprintSecretId}
        fingerprint={
          fingerprintSecretId === null
            ? null
            : (snapshot.secret_fingerprints[String(fingerprintSecretId)] ?? null)
        }
        onClose={() => setFingerprintSecretId(null)}
      />

      <MediaLightbox media={store.lightboxMedia} onClose={() => store.setLightboxMedia(null)} />

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        chats={snapshot.chats}
        openChat={openChat}
        topicsByChat={snapshot.topics}
        agents={snapshot.agents}
        health={snapshot.health}
        onOpenChat={openChatFromPalette}
        onPopOutChat={handlePopOutChat}
        onOpenTopic={(chatId, threadId) => {
          openChatFromPalette(chatId);
          setActiveTopic(chatId, threadId);
        }}
        onSelectAgent={(agentId) => {
          setSelectedAgentId(agentId);
          if (planeMode === "telegram") setPlaneMode("split");
        }}
        onSelectPlane={setPlaneMode}
        onOpenProxy={() => setProxyModalOpen(true)}
        onDispatch={dispatch}
      />
    </div>
  );
}
