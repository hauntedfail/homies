import { useCallback, useEffect, useMemo, useState } from "react";
import { createCoreBridge, type CoreBridge } from "../ipc/bridge";
import type {
  AppStateSnapshot,
  CoreCommand,
  CoreEvent,
  ScopeFilter,
  UnifiedMessage,
} from "../types/core";

export function useHomiesStore(providedBridge?: CoreBridge) {
  const bridge = useMemo(() => providedBridge ?? createCoreBridge(), [providedBridge]);
  const [snapshot, setSnapshot] = useState<AppStateSnapshot | null>(null);
  const [scopeFilter, setScopeFilter] = useState<ScopeFilter>("all");
  const [gatewayFilterId, setGatewayFilterId] = useState<string | null>(null);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [gatewayManagerOpen, setGatewayManagerOpen] = useState(false);
  const [newGroupOpen, setNewGroupOpen] = useState(false);
  const [newChatOpen, setNewChatOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [replyTarget, setReplyTarget] = useState<UnifiedMessage | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(null);
  const [subagentTail, setSubagentTail] = useState<{
    gatewayId: string;
    subagentId: string;
    tail: unknown;
  } | null>(null);

  useEffect(() => {
    let mounted = true;
    const unsub = bridge.subscribe((ev: CoreEvent) => {
      if (!mounted) return;
      switch (ev.event) {
        case "state_updated":
          setSnapshot(ev.snapshot);
          break;
        case "group_creation_updated":
          setSnapshot((prev) => (prev ? { ...prev, group_creation: ev.progress } : prev));
          break;
        case "subagent_tail_received":
          setSubagentTail({
            gatewayId: ev.gateway_id,
            subagentId: ev.subagent_id,
            tail: ev.tail,
          });
          break;
        case "toast_notice":
          if (ev.level === "error") {
            setBannerError(ev.message);
          }
          break;
      }
    });

    void bridge
      .getSnapshot()
      .then((snap) => {
        if (mounted) setSnapshot(snap);
      })
      .catch((err) => {
        if (mounted) setBannerError(err instanceof Error ? err.message : String(err));
      });

    return () => {
      mounted = false;
      unsub();
    };
  }, [bridge]);

  const dispatch = useCallback(
    async (command: CoreCommand): Promise<void> => {
      try {
        await bridge.dispatch(command);
        if (command.command === "open_conversation") {
          setReplyTarget(null);
          setBannerError(null);
        }
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    },
    [bridge],
  );

  const openChatWindow = useCallback(
    async (conversationId: string, title: string): Promise<void> => {
      if (!bridge.openChatWindow) return;
      try {
        await bridge.openChatWindow(conversationId, title);
      } catch (err) {
        setBannerError(err instanceof Error ? err.message : String(err));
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
        setBannerError(err instanceof Error ? err.message : String(err));
      }
    },
    [bridge],
  );

  const focusMainWindow = useCallback(async (): Promise<void> => {
    if (!bridge.focusMainWindow) return;
    try {
      await bridge.focusMainWindow();
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : String(err));
    }
  }, [bridge]);

  return {
    bridge,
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
    bannerError,
    dismissError: () => setBannerError(null),
    subagentTail,
    openChatWindow,
    setWindowAlwaysOnTop,
    focusMainWindow,
    dispatch,
  };
}
