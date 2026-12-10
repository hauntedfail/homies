import type {
  GatewayView,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";

export function resolveProfileAvatar(
  gateways: GatewayView[],
  gatewayId?: string | null,
  profile?: string | null,
): string | null {
  if (!gatewayId) return null;
  const gw = gateways.find((g) => g.gateway_id === gatewayId);
  if (!gw?.profile_avatars) return null;
  const key = profile || "default";
  return gw.profile_avatars[key] ?? gw.profile_avatars.default ?? null;
}

export interface GroupMemberAvatarTile {
  src: string | null;
  name: string;
  seed: string;
}

export interface ResolvedConversationAvatar {
  src: string | null;
  name: string;
  seed: string;
  isGroup: boolean;
  memberAvatars?: GroupMemberAvatarTile[];
}

export function isConversationCallCompatible(
  conversation: UnifiedConversationSummary | null,
  gateways: GatewayView[],
): boolean {
  if (!conversation) return false;
  const gwIds =
    conversation.participating_gateway_ids.length > 0
      ? conversation.participating_gateway_ids
      : [conversation.gateway_id];
  return gwIds.some((id) => {
    const gw = gateways.find((g) => g.gateway_id === id);
    return Boolean(gw?.connected && gw.conduit_plugin_available);
  });
}

/**
 * Resolves the avatar for a conversation header or sidebar row.
 * Group chats always resolve to group identity (composite member tiles, never a single sender).
 */
export function resolveConversationAvatar(
  conversation: UnifiedConversationSummary,
  gateways: GatewayView[],
): ResolvedConversationAvatar {
  if (conversation.kind === "group") {
    const memberAvatars: GroupMemberAvatarTile[] = conversation.members.slice(0, 4).map((m) => ({
      src: resolveProfileAvatar(gateways, m.gateway_id, m.profile),
      name: m.display_name,
      seed: `${m.gateway_id ?? "peer"}:${m.profile ?? m.handle}`,
    }));
    return {
      src: null,
      name: conversation.title,
      seed: conversation.room_id || conversation.id,
      isGroup: true,
      memberAvatars,
    };
  }

  const gw = gateways.find((g) => g.gateway_id === conversation.gateway_id);
  const profileName = conversation.profile ?? "default";
  const profileInfo = gw?.profiles.find((p) => p.name === profileName);
  return {
    src: resolveProfileAvatar(gateways, conversation.gateway_id, profileName),
    name: profileInfo?.display_name || conversation.title,
    seed: `${conversation.gateway_id}:${profileName}`,
    isGroup: false,
  };
}

export function resolveMessageSenderAvatar(
  message: UnifiedMessage,
  conversation: UnifiedConversationSummary | null,
  gateways: GatewayView[],
): { src: string | null; seed: string } {
  if (message.is_outgoing) {
    return { src: null, seed: "you" };
  }

  if (conversation?.kind === "group") {
    const member = conversation.members.find(
      (m) =>
        (message.sender_handle && m.handle === message.sender_handle) ||
        m.display_name === message.sender_name ||
        (message.sender_gateway_label && m.gateway_label === message.sender_gateway_label),
    );
    const gwId = member?.gateway_id ?? message.sender_gateway_label ?? conversation.gateway_id;
    const profile = member?.profile ?? "default";
    return {
      src: resolveProfileAvatar(gateways, gwId, profile),
      seed: `${gwId}:${profile}:${message.sender_name}`,
    };
  }

  const gwId = conversation?.gateway_id ?? message.sender_gateway_label;
  const profile = conversation?.profile ?? "default";
  return {
    src: resolveProfileAvatar(gateways, gwId, profile),
    seed: `${gwId ?? "agent"}:${profile}`,
  };
}
