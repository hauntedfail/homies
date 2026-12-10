import { useCallback, useEffect, useState } from "react";
import type { IncomingCall } from "../types/core";
import { subscribeCallMessages } from "../utils/callChannel";

interface UseDetachedCallWindowParams {
  incomingCall: IncomingCall | null;
  openCallWindow: (conversationId: string, title: string) => Promise<boolean>;
}

/**
 * Keeps the main window's compact call sheet from duplicating the detached call window:
 * incoming rings and outgoing calls open (or focus) the call window, and closing it restores
 * the in-app surface.
 */
export function useDetachedCallWindow({
  incomingCall,
  openCallWindow,
}: UseDetachedCallWindowParams) {
  const [detached, setDetached] = useState(false);

  useEffect(() => {
    const unsubscribe = subscribeCallMessages((message) => {
      if (message.role === "call" && message.type === "action" && message.action === "closed") {
        setDetached(false);
      }
    });
    return unsubscribe;
  }, []);

  const open = useCallback(
    async (conversationId: string, title: string) => {
      const opened = await openCallWindow(conversationId, title);
      setDetached(opened);
      return opened;
    },
    [openCallWindow],
  );

  useEffect(() => {
    if (!incomingCall) return;
    const conversationId = incomingCall.participant.conversation_id ?? `call:${incomingCall.call_id}`;
    void open(conversationId, incomingCall.participant.display_name);
  }, [incomingCall?.call_id, incomingCall, open]);

  return { detached, open };
}
