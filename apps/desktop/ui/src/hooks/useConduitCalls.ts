import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ActiveCall,
  AppStateSnapshot,
  CallHistoryEntry,
  CallRing,
  CoreCommand,
  CoreEvent,
  IncomingCall,
  OutgoingCall,
  UnifiedConversationSummary,
} from "../types/core";
import { resolveConversationAvatar, resolveProfileAvatar } from "../utils/avatars";
import { publishCallState, subscribeCallMessages } from "../utils/callChannel";

const RING_POLL_INTERVAL_MS = 3500;
const PRESENCE_RENEW_INTERVAL_MS = 60000;

interface UseConduitCallsParams {
  snapshot: AppStateSnapshot | null;
  dispatch: (command: CoreCommand) => Promise<void>;
}

function ringToSessionIds(ring: CallRing): string[] {
  if (Array.isArray(ring.session_ids) && ring.session_ids.length > 0) {
    return ring.session_ids;
  }
  return ring.session_id ? [ring.session_id] : [];
}

function isSettledMissed(ring: CallRing): boolean {
  const s = (ring.status ?? ring.state ?? "").toLowerCase();
  return s === "missed" || s === "expired" || s === "timeout";
}

function isTerminalState(state: string): boolean {
  const s = state.toLowerCase();
  return s === "ended" || s === "declined" || s === "missed" || s === "cancelled" || s === "canceled";
}

export function useConduitCalls({ snapshot, dispatch }: UseConduitCallsParams) {
  const [rings, setRings] = useState<CallRing[]>([]);
  const [incomingCall, setIncomingCall] = useState<IncomingCall | null>(null);
  const [outgoingCall, setOutgoingCall] = useState<OutgoingCall | null>(null);
  const [activeCall, setActiveCall] = useState<ActiveCall | null>(null);
  const [callHistory, setCallHistory] = useState<CallHistoryEntry[]>([]);

  const afterByGatewayRef = useRef<Record<string, number>>({});
  const settledCallIdsRef = useRef<Set<string>>(new Set());
  const snapshotRef = useRef<AppStateSnapshot | null>(snapshot);
  const incomingRef = useRef<IncomingCall | null>(incomingCall);
  const outgoingRef = useRef<OutgoingCall | null>(outgoingCall);
  const activeRef = useRef<ActiveCall | null>(activeCall);

  snapshotRef.current = snapshot;
  incomingRef.current = incomingCall;
  outgoingRef.current = outgoingCall;
  activeRef.current = activeCall;

  const publishSnapshot = useCallback(() => {
    publishCallState({
      active: activeRef.current,
      outgoing: outgoingRef.current,
      incoming: incomingRef.current,
    });
  }, []);

  const appendHistory = useCallback((entry: CallHistoryEntry) => {
    setCallHistory((prev) => [entry, ...prev.filter((e) => e.call_id !== entry.call_id)].slice(0, 30));
  }, []);

  const buildIncomingFromRing = useCallback((gwId: string, ring: CallRing): IncomingCall => {
    const snap = snapshotRef.current;
    const conv = snap?.conversations.find(
      (c) =>
        (ring.conversation_id && c.id === ring.conversation_id) ||
        (ring.session_id && c.session_id === ring.session_id) ||
        (c.gateway_id === gwId && c.kind === "direct"),
    );
    const profile = ring.profile ?? conv?.profile ?? "default";
    const displayName =
      ring.title ??
      conv?.title ??
      snap?.gateways.find((g) => g.gateway_id === gwId)?.display_name ??
      gwId;
    const avatarSrc = resolveProfileAvatar(snap?.gateways ?? [], gwId, profile);

    return {
      call_id: ring.call_id || ring.id || `ring-${Date.now()}`,
      gateway_id: gwId,
      session_ids: ringToSessionIds(ring),
      participant: {
        conversation_id: ring.conversation_id ?? conv?.id ?? null,
        gateway_id: gwId,
        profile,
        display_name: displayName,
        avatar_src: avatarSrc,
      },
      title: ring.title ?? displayName,
      reason: ring.reason ?? null,
      age_s: ring.age_s ?? null,
      ringing_since: ring.created_at ?? Math.floor(Date.now() / 1000),
    };
  }, []);

  const handleCallEvent = useCallback(
    (ev: CoreEvent) => {
      if (ev.event === "call_rings_received") {
        afterByGatewayRef.current[ev.gateway_id] = ev.now;
        setRings((prev) => [
          ...prev.filter((r) => (r.gateway_id ?? ev.gateway_id) !== ev.gateway_id),
          ...ev.rings.map((r) => ({ ...r, gateway_id: r.gateway_id ?? ev.gateway_id })),
        ]);

        for (const ring of ev.rings) {
          const callId = ring.call_id || ring.id || "";
          if (!callId) continue;

          if (isSettledMissed(ring)) {
            if (!settledCallIdsRef.current.has(callId)) {
              settledCallIdsRef.current.add(callId);
              const candidate = buildIncomingFromRing(ev.gateway_id, ring);
              appendHistory({
                call_id: callId,
                gateway_id: ev.gateway_id,
                display_name: candidate.participant.display_name,
                direction: "incoming",
                outcome: "missed",
                timestamp: ev.now,
              });
              void dispatch({
                command: "decline_conduit_call",
                gateway_id: ev.gateway_id,
                call_id: callId,
                session_ids: candidate.session_ids,
                outcome: "missed",
                title: candidate.title ?? undefined,
                reason: candidate.reason ?? undefined,
                age_s: candidate.age_s ?? undefined,
              });
            }
            if (incomingRef.current?.call_id === callId) {
              setIncomingCall(null);
            }
            continue;
          }

          if (settledCallIdsRef.current.has(callId)) continue;
          if (activeRef.current?.call_id === callId) continue;

          const incoming = buildIncomingFromRing(ev.gateway_id, ring);
          if (
            outgoingRef.current &&
            (outgoingRef.current.participant.gateway_id === ev.gateway_id ||
              (incoming.participant.conversation_id &&
                outgoingRef.current.conversation_id === incoming.participant.conversation_id))
          ) {
            setOutgoingCall(null);
          }
          setIncomingCall(incoming);
          break;
        }
        return;
      }

      if (ev.event === "call_state_changed") {
        const stateLower = ev.state.toLowerCase();
        if (stateLower === "active" || stateLower === "connected") {
          setActiveCall((prev) =>
            prev && prev.call_id === ev.call_id ? { ...prev, status: "active" } : prev,
          );
          return;
        }
        if (isTerminalState(stateLower)) {
          const outcome =
            stateLower === "declined" || stateLower === "missed" || stateLower === "cancelled"
              ? (stateLower as CallHistoryEntry["outcome"])
              : "ended";
          if (!settledCallIdsRef.current.has(ev.call_id)) {
            settledCallIdsRef.current.add(ev.call_id);
            const name =
              activeRef.current?.call_id === ev.call_id
                ? activeRef.current.participant.display_name
                : incomingRef.current?.call_id === ev.call_id
                  ? incomingRef.current.participant.display_name
                  : ev.gateway_id;
            appendHistory({
              call_id: ev.call_id,
              gateway_id: ev.gateway_id,
              display_name: name,
              direction: activeRef.current?.direction ?? "incoming",
              outcome,
              timestamp: Math.floor(Date.now() / 1000),
            });
          }
          setRings((prev) => prev.filter((r) => (r.call_id || r.id) !== ev.call_id));
          setIncomingCall((prev) => (prev?.call_id === ev.call_id ? null : prev));
          setActiveCall((prev) => (prev?.call_id === ev.call_id ? null : prev));
        }
      }
    },
    [appendHistory, buildIncomingFromRing, dispatch],
  );

  // Poll call rings every 3.5s for connected Conduit-capable gateways while unlocked.
  useEffect(() => {
    if (!snapshot || snapshot.locked) return;
    const pollEligible = () => {
      const snap = snapshotRef.current;
      if (!snap || snap.locked) return;
      for (const gw of snap.gateways) {
        if (!gw.connected || !gw.conduit_plugin_available) continue;
        if (activeRef.current?.gateway_id === gw.gateway_id) continue;
        const after = afterByGatewayRef.current[gw.gateway_id] ?? null;
        void dispatch({ command: "poll_call_rings", gateway_id: gw.gateway_id, after });
      }
    };

    const id = window.setInterval(pollEligible, RING_POLL_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [Boolean(snapshot && !snapshot.locked), dispatch]);

  // Renew presence every 60s while an active call is in progress.
  useEffect(() => {
    if (!activeCall) return;
    const id = window.setInterval(() => {
      const cur = activeRef.current;
      if (!cur) return;
      void dispatch({
        command: "answer_conduit_call",
        gateway_id: cur.gateway_id,
        call_id: cur.call_id,
        session_ids: cur.session_ids,
        hold_s: 300,
      });
    }, PRESENCE_RENEW_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [activeCall?.call_id, dispatch]);

  const requestCall = useCallback(
    async (conversation: UnifiedConversationSummary, reason?: string) => {
      const snap = snapshotRef.current;
      const resolved = resolveConversationAvatar(conversation, snap?.gateways ?? []);
      const cleanReason = reason?.trim() || "Voice call requested from Homies";
      setOutgoingCall({
        request_id: `out-${Date.now()}`,
        conversation_id: conversation.id,
        participant: {
          conversation_id: conversation.id,
          gateway_id: conversation.gateway_id,
          profile: conversation.profile ?? "default",
          display_name: conversation.title,
          avatar_src: resolved.src,
        },
        reason: cleanReason,
        started_at: Math.floor(Date.now() / 1000),
      });
      await dispatch({
        command: "request_conduit_call",
        conversation_id: conversation.id,
        reason: cleanReason,
      });
    },
    [dispatch],
  );

  const cancelOutgoingCall = useCallback(() => {
    const cur = outgoingRef.current;
    if (!cur) return;
    setOutgoingCall(null);
    appendHistory({
      call_id: cur.request_id,
      gateway_id: cur.participant.gateway_id,
      display_name: cur.participant.display_name,
      direction: "outgoing",
      outcome: "cancelled",
      timestamp: Math.floor(Date.now() / 1000),
    });
  }, [appendHistory]);

  const acceptIncomingCall = useCallback(async () => {
    const accepted = incomingRef.current;
    if (!accepted) return;
    setIncomingCall(null);
    setOutgoingCall(null);
    setActiveCall({
      call_id: accepted.call_id,
      gateway_id: accepted.gateway_id,
      session_ids: accepted.session_ids,
      participant: accepted.participant,
      direction: "incoming",
      status: "active",
      started_at: Math.floor(Date.now() / 1000),
      muted: false,
      speaker: true,
    });
    await dispatch({
      command: "answer_conduit_call",
      gateway_id: accepted.gateway_id,
      call_id: accepted.call_id,
      session_ids: accepted.session_ids,
      hold_s: 300,
    });
  }, [dispatch]);

  const declineIncomingCall = useCallback(async () => {
    const declined = incomingRef.current;
    if (!declined) return;
    settledCallIdsRef.current.add(declined.call_id);
    setIncomingCall(null);
    appendHistory({
      call_id: declined.call_id,
      gateway_id: declined.gateway_id,
      display_name: declined.participant.display_name,
      direction: "incoming",
      outcome: "declined",
      timestamp: Math.floor(Date.now() / 1000),
    });
    await dispatch({
      command: "decline_conduit_call",
      gateway_id: declined.gateway_id,
      call_id: declined.call_id,
      session_ids: declined.session_ids,
      outcome: "declined",
      title: declined.title ?? undefined,
      reason: declined.reason ?? undefined,
      age_s: declined.age_s ?? undefined,
    });
  }, [appendHistory, dispatch]);

  const endActiveCall = useCallback(async () => {
    const ending = activeRef.current;
    if (!ending) return;
    settledCallIdsRef.current.add(ending.call_id);
    setActiveCall(null);
    appendHistory({
      call_id: ending.call_id,
      gateway_id: ending.gateway_id,
      display_name: ending.participant.display_name,
      direction: ending.direction,
      outcome: "ended",
      timestamp: Math.floor(Date.now() / 1000),
    });
    await dispatch({
      command: "answer_conduit_call",
      gateway_id: ending.gateway_id,
      call_id: ending.call_id,
      session_ids: ending.session_ids,
      hold_s: 0,
    });
  }, [appendHistory, dispatch]);

  const toggleCallMute = useCallback(() => {
    setActiveCall((prev) => (prev ? { ...prev, muted: !prev.muted } : prev));
  }, []);

  const toggleCallSpeaker = useCallback(() => {
    setActiveCall((prev) => (prev ? { ...prev, speaker: !prev.speaker } : prev));
  }, []);

  useEffect(() => {
    publishSnapshot();
  }, [publishSnapshot, activeCall, outgoingCall, incomingCall]);

  useEffect(() => {
    const unsubscribe = subscribeCallMessages((message) => {
      if (message.role !== "call") return;
      if (message.type === "ready") {
        publishSnapshot();
        return;
      }
      if (message.type !== "action") return;
      switch (message.action) {
        case "accept":
          void acceptIncomingCall();
          break;
        case "decline":
          void declineIncomingCall();
          break;
        case "end":
          void endActiveCall();
          break;
        case "cancel":
          cancelOutgoingCall();
          break;
        case "mute":
          toggleCallMute();
          break;
        case "speaker":
          toggleCallSpeaker();
          break;
        case "closed":
          break;
      }
    });
    return unsubscribe;
  }, [
    acceptIncomingCall,
    cancelOutgoingCall,
    declineIncomingCall,
    endActiveCall,
    publishSnapshot,
    toggleCallMute,
    toggleCallSpeaker,
  ]);

  return {
    rings,
    incomingCall,
    outgoingCall,
    activeCall,
    callHistory,
    handleCallEvent,
    requestCall,
    cancelOutgoingCall,
    acceptIncomingCall,
    declineIncomingCall,
    endActiveCall,
    toggleCallMute,
    toggleCallSpeaker,
  };
}
