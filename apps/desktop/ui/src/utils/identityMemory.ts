import type { GatewayView, UnifiedConversationSummary } from "../types/core";

/**
 * Formats a server-supplied file revision timestamp into compact DD.MM.YY form.
 * Returns null when the timestamp is absent or unparseable so dates are never fabricated.
 */
export function formatIdentityDate(raw?: string | null): string | null {
  if (!raw) return null;
  const trimmed = raw.trim();
  if (!trimmed) return null;

  const isoDate = /^(\d{4})-(\d{2})-(\d{2})/.exec(trimmed);
  if (isoDate) {
    const yy = isoDate[1].slice(-2);
    return `${isoDate[3]}.${isoDate[2]}.${yy}`;
  }

  const numeric = Number(trimmed);
  if (Number.isFinite(numeric) && numeric > 0) {
    const ms = numeric >= 1e12 ? numeric : numeric * 1000;
    const date = new Date(ms);
    if (!Number.isNaN(date.getTime())) {
      const dd = String(date.getUTCDate()).padStart(2, "0");
      const mm = String(date.getUTCMonth() + 1).padStart(2, "0");
      const yy = String(date.getUTCFullYear()).slice(-2);
      return `${dd}.${mm}.${yy}`;
    }
  }

  const parsed = Date.parse(trimmed);
  if (Number.isNaN(parsed)) return null;
  const date = new Date(parsed);
  const dd = String(date.getUTCDate()).padStart(2, "0");
  const mm = String(date.getUTCMonth() + 1).padStart(2, "0");
  const yy = String(date.getUTCFullYear()).slice(-2);
  return `${dd}.${mm}.${yy}`;
}

/**
 * Resolves the real active profile identifier for a direct conversation on its gateway.
 * Returns null when neither the conversation nor the gateway exposes a real profile name.
 */
export function resolveActiveProfileName(
  conversation: UnifiedConversationSummary | null,
  gateway: GatewayView | null,
): string | null {
  const convProfile = conversation?.profile?.trim();
  if (convProfile) return convProfile;
  const active = gateway?.profiles.find((p) => p.active)?.name?.trim();
  if (active) return active;
  return null;
}

/**
 * Derives a concise, factual connection/activity label from real conversation and gateway state.
 */
export function resolveIdentityStatusLabel(
  conversation: UnifiedConversationSummary,
  gateway: GatewayView | null,
): string {
  if (!gateway) return "Offline";
  if (gateway.connecting) return "Connecting";
  if (!gateway.connected) return "Disconnected";
  if (conversation.working) return "Working";
  if (conversation.blocked) return "Waiting";
  return "Connected";
}
