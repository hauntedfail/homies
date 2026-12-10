// Conduit call ring and lifecycle DTOs shared by the UI and the Rust wire contract.

export interface CallParticipant {
  conversation_id?: string | null;
  gateway_id: string;
  profile?: string | null;
  display_name: string;
  avatar_src?: string | null;
}

export interface CallRing {
  call_id: string;
  id?: string | null;
  gateway_id?: string | null;
  profile?: string | null;
  title?: string | null;
  reason?: string | null;
  session_ids?: string[];
  session_id?: string | null;
  conversation_id?: string | null;
  age_s?: number | null;
  created_at?: number | null;
  expires_at?: number | null;
  status?: string | null;
  state?: string | null;
}

export interface IncomingCall {
  call_id: string;
  gateway_id: string;
  session_ids: string[];
  participant: CallParticipant;
  title?: string | null;
  reason?: string | null;
  age_s?: number | null;
  ringing_since: number;
}

export interface OutgoingCall {
  request_id: string;
  conversation_id: string;
  participant: CallParticipant;
  reason?: string | null;
  started_at: number;
}

export interface ActiveCall {
  call_id: string;
  gateway_id: string;
  session_ids: string[];
  participant: CallParticipant;
  direction: "incoming" | "outgoing";
  status: "ringing" | "connecting" | "active" | "connected";
  started_at: number;
  muted: boolean;
  speaker: boolean;
}

export interface CallHistoryEntry {
  call_id: string;
  gateway_id: string;
  display_name: string;
  direction: "incoming" | "outgoing";
  outcome: "answered" | "declined" | "missed" | "cancelled" | "ended";
  timestamp: number;
}
