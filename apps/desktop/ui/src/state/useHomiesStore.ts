import { useCallback, useEffect, useState } from "react";
import { createCoreBridge, type CoreBridge } from "../ipc/bridge";
import { describeDispatchFailure, isAgentPlaneCommand, type DispatchWithResult } from "./planes";
import type {
  AppStateSnapshot,
  CoreCommand,
  CoreEvent,
  Message,
  PlaneMode,
} from "../types/core";

export interface ComposerContext {
  replyTo?: Message | null;
  editTarget?: Message | null;
}

export interface LightboxMedia {
  src: string;
  caption?: string;
  isVaulted?: boolean;
}

export interface HomiesStore {
  snapshot: AppStateSnapshot | null;
  planeMode: PlaneMode;
  setPlaneMode: (mode: PlaneMode) => void;
  activeTopicByChat: Record<number, number>;
  setActiveTopic: (chatId: number, threadId: number) => void;
  selectedAgentId: string | null;
  setSelectedAgentId: (agentId: string | null) => void;
  composerContext: ComposerContext;
  setComposerContext: (ctx: ComposerContext) => void;
  proxyModalOpen: boolean;
  setProxyModalOpen: (open: boolean) => void;
  aboutOpen: boolean;
  setAboutOpen: (open: boolean) => void;
  lightboxMedia: LightboxMedia | null;
  setLightboxMedia: (media: LightboxMedia | null) => void;
  fingerprintSecretId: number | null;
  setFingerprintSecretId: (secretChatId: number | null) => void;
  paletteOpen: boolean;
  setPaletteOpen: (open: boolean) => void;
  searchOpen: boolean;
  setSearchOpen: (open: boolean) => void;
  telegramBannerError: string | null;
  dismissTelegramError: () => void;
  agentBannerError: string | null;
  dismissAgentError: () => void;
  subagentTail: Record<string, string[]>;
  resolveMediaUrl: (localPath: string) => Promise<string>;
  readSecretMedia: (chatId: number, mediaId: string, mimeType: string) => Promise<string>;
  openChatWindow: (chatId: number, title: string) => Promise<string | null>;
  setWindowAlwaysOnTop: (alwaysOnTop: boolean) => Promise<void>;
  focusMainWindow: () => Promise<void>;
  /** Never rejects: failures are routed to the owning plane's banner and reported as false. */
  dispatch: DispatchWithResult;
}

function applyCoreEvent(prev: AppStateSnapshot | null, ev: CoreEvent): AppStateSnapshot | null {
  if (ev.event === "state_updated") {
    return ev.snapshot;
  }
  if (!prev) return prev;
  switch (ev.event) {
    case "account_switched":
      return {
        ...prev,
        active_account_id: ev.account_id,
        open_chat_id: null,
        open_chat_messages: [],
        open_chat_has_more: false,
        open_chat_oldest_message_id: null,
        accounts: prev.accounts.map((a) => ({ ...a, is_active: a.id === ev.account_id })),
      };
    case "auth_state_changed":
      return {
        ...prev,
        accounts: prev.accounts.map((a) =>
          a.id === ev.account_id ? { ...a, auth_state: ev.state } : a,
        ),
      };
    case "chat_updated": {
      const exists = prev.chats.some((c) => c.id === ev.chat.id);
      const chats = exists
        ? prev.chats.map((c) => (c.id === ev.chat.id ? ev.chat : c))
        : [ev.chat, ...prev.chats];
      return { ...prev, chats };
    }
    case "messages_updated":
      if (prev.open_chat_id !== ev.chat_id) return prev;
      return {
        ...prev,
        open_chat_messages: ev.messages,
        open_chat_has_more: ev.has_more_history,
        open_chat_oldest_message_id: ev.oldest_message_id ?? prev.open_chat_oldest_message_id,
      };
    case "secret_chat_updated": {
      const exists = prev.secret_chats.some((s) => s.id === ev.secret_chat.id);
      const secret_chats = exists
        ? prev.secret_chats.map((s) => (s.id === ev.secret_chat.id ? ev.secret_chat : s))
        : [...prev.secret_chats, ev.secret_chat];
      return { ...prev, secret_chats };
    }
    case "secret_fingerprint_ready":
      return {
        ...prev,
        secret_fingerprints: {
          ...prev.secret_fingerprints,
          [String(ev.secret_chat_id)]: ev.fingerprint,
        },
      };
    case "topic_updated": {
      const key = String(ev.chat_id);
      const list = prev.topics[key] ?? [];
      const exists = list.some((t) => t.message_thread_id === ev.topic.message_thread_id);
      const nextList = exists
        ? list.map((t) => (t.message_thread_id === ev.topic.message_thread_id ? ev.topic : t))
        : [...list, ev.topic];
      return { ...prev, topics: { ...prev.topics, [key]: nextList } };
    }
    case "bot_topic_degraded": {
      const degraded = prev.degraded_bot_chats.includes(ev.chat_id)
        ? prev.degraded_bot_chats
        : [...prev.degraded_bot_chats, ev.chat_id];
      return { ...prev, degraded_bot_chats: degraded };
    }
    case "sponsored_messages_loaded":
      return {
        ...prev,
        sponsored_messages: {
          ...prev.sponsored_messages,
          [String(ev.chat_id)]: ev.messages,
        },
      };
    case "draft_stream_updated": {
      const exists = prev.draft_streams.some(
        (d) =>
          d.chat_id === ev.draft.chat_id &&
          d.forum_topic_id === ev.draft.forum_topic_id &&
          d.draft_id === ev.draft.draft_id,
      );
      const draft_streams = exists
        ? prev.draft_streams.map((d) =>
            d.chat_id === ev.draft.chat_id &&
            d.forum_topic_id === ev.draft.forum_topic_id &&
            d.draft_id === ev.draft.draft_id
              ? ev.draft
              : d,
          )
        : [...prev.draft_streams, ev.draft];
      return { ...prev, draft_streams };
    }
    case "media_updated":
      return {
        ...prev,
        media_files: {
          ...(prev.media_files ?? {}),
          [String(ev.file.file_id)]: ev.file,
        },
      };
    case "agent_plane_updated": {
      const exists = prev.agents.some((a) => a.agent_id === ev.session.agent_id);
      const agents = exists
        ? prev.agents.map((a) => (a.agent_id === ev.session.agent_id ? ev.session : a))
        : [...prev.agents, ev.session];
      return {
        ...prev,
        agents,
        health: {
          ...prev.health,
          hermes_total_agents: agents.length,
          hermes_connected_agents: agents.filter((a) => a.connected).length,
        },
      };
    }
    case "agent_prompt_received": {
      const agents = prev.agents.map((a) => {
        if (a.agent_id !== ev.agent_id) return a;
        const already = a.pending_prompts.some((p) => p.id === ev.request.id);
        return already ? a : { ...a, pending_prompts: [...a.pending_prompts, ev.request] };
      });
      return { ...prev, agents };
    }
    case "telegram_error":
      return {
        ...prev,
        health: { ...prev.health, telegram_last_error: ev.message },
      };
    case "agent_error":
      return {
        ...prev,
        health: { ...prev.health, hermes_last_error: ev.message },
      };
    default:
      return prev;
  }
}

export function useHomiesStore(injectedBridge?: CoreBridge): HomiesStore {
  const [bridge] = useState<CoreBridge>(() => injectedBridge ?? createCoreBridge());
  const [snapshot, setSnapshot] = useState<AppStateSnapshot | null>(null);
  const [planeMode, setPlaneMode] = useState<PlaneMode>("split");
  const [activeTopicByChat, setActiveTopicByChat] = useState<Record<number, number>>({});
  const [selectedAgentId, setSelectedAgentId] = useState<string | null>(null);
  const [composerContext, setComposerContext] = useState<ComposerContext>({});
  const [proxyModalOpen, setProxyModalOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [lightboxMedia, setLightboxMedia] = useState<LightboxMedia | null>(null);
  const [fingerprintSecretId, setFingerprintSecretId] = useState<number | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [telegramBannerError, setTelegramBannerError] = useState<string | null>(null);
  const [agentBannerError, setAgentBannerError] = useState<string | null>(null);
  const [subagentTail, setSubagentTail] = useState<Record<string, string[]>>({});

  useEffect(() => {
    let mounted = true;
    bridge
      .getSnapshot()
      .then((initial) => {
        if (!mounted) return;
        setSnapshot(initial);
        if (initial.agents.length > 0) {
          setSelectedAgentId((curr) => curr ?? initial.agents[0].agent_id);
        }
        if (initial.health.telegram_last_error) {
          setTelegramBannerError(initial.health.telegram_last_error);
        }
        if (initial.health.hermes_last_error) {
          setAgentBannerError(initial.health.hermes_last_error);
        }
      })
      .catch((err: unknown) => {
        if (mounted) setTelegramBannerError(describeDispatchFailure(err));
      });

    const unsubscribe = bridge.subscribe((ev) => {
      if (!mounted) return;
      setSnapshot((prev) => applyCoreEvent(prev, ev));
      if (ev.event === "telegram_error") {
        setTelegramBannerError(ev.message);
      } else if (ev.event === "agent_error") {
        setAgentBannerError(ev.message);
      } else if (ev.event === "secret_fingerprint_ready") {
        setFingerprintSecretId(ev.secret_chat_id);
      } else if (ev.event === "command_ack" && ev.command === "tail_subagent") {
        const detail = ev.detail as { subagent_id?: string; lines?: string[] } | null;
        if (detail?.subagent_id && Array.isArray(detail.lines)) {
          setSubagentTail((prev) => ({ ...prev, [detail.subagent_id!]: detail.lines! }));
        }
      }
    });

    return () => {
      mounted = false;
      unsubscribe();
    };
  }, [bridge]);

  const setActiveTopic = useCallback((chatId: number, threadId: number) => {
    setActiveTopicByChat((prev) => ({ ...prev, [chatId]: threadId }));
  }, []);

  const dispatch = useCallback(
    async (command: CoreCommand): Promise<boolean> => {
      try {
        await bridge.dispatch(command);
        return true;
      } catch (err) {
        const message = describeDispatchFailure(err);
        if (isAgentPlaneCommand(command)) {
          setAgentBannerError(message);
        } else {
          setTelegramBannerError(message);
        }
        return false;
      }
    },
    [bridge],
  );

  const resolveMediaUrl = useCallback(
    async (localPath: string): Promise<string> => {
      if (bridge.resolveMediaUrl) return bridge.resolveMediaUrl(localPath);
      return localPath;
    },
    [bridge],
  );

  const readSecretMedia = useCallback(
    async (chatId: number, mediaId: string, mimeType: string): Promise<string> => {
      if (bridge.readSecretMedia) return bridge.readSecretMedia(chatId, mediaId, mimeType);
      throw new Error("Secret media vault reader unavailable");
    },
    [bridge],
  );

  const openChatWindow = useCallback(
    async (chatId: number, title: string): Promise<string | null> => {
      if (!bridge.openChatWindow) return null;
      try {
        return await bridge.openChatWindow(chatId, title);
      } catch (err) {
        setTelegramBannerError(describeDispatchFailure(err));
        return null;
      }
    },
    [bridge],
  );

  const setWindowAlwaysOnTop = useCallback(
    async (alwaysOnTop: boolean): Promise<void> => {
      if (!bridge.setWindowAlwaysOnTop) return;
      try {
        await bridge.setWindowAlwaysOnTop(alwaysOnTop);
      } catch (err) {
        setTelegramBannerError(describeDispatchFailure(err));
      }
    },
    [bridge],
  );

  const focusMainWindow = useCallback(async (): Promise<void> => {
    if (!bridge.focusMainWindow) return;
    try {
      await bridge.focusMainWindow();
    } catch (err) {
      setTelegramBannerError(describeDispatchFailure(err));
    }
  }, [bridge]);

  return {
    snapshot,
    planeMode,
    setPlaneMode,
    activeTopicByChat,
    setActiveTopic,
    selectedAgentId,
    setSelectedAgentId,
    composerContext,
    setComposerContext,
    proxyModalOpen,
    setProxyModalOpen,
    aboutOpen,
    setAboutOpen,
    lightboxMedia,
    setLightboxMedia,
    fingerprintSecretId,
    setFingerprintSecretId,
    paletteOpen,
    setPaletteOpen,
    searchOpen,
    setSearchOpen,
    telegramBannerError,
    dismissTelegramError: () => setTelegramBannerError(null),
    agentBannerError,
    dismissAgentError: () => setAgentBannerError(null),
    subagentTail,
    resolveMediaUrl,
    readSecretMedia,
    openChatWindow,
    setWindowAlwaysOnTop,
    focusMainWindow,
    dispatch,
  };
}
