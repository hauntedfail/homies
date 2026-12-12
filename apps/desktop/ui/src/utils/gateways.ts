import type { GatewayView } from "../types/core";

export function isLoopbackGateway(gateway: GatewayView): boolean {
  if (typeof gateway.loopback === "boolean") {
    return gateway.loopback;
  }
  return /(^|\/\/)(localhost|127\.0\.0\.1|\[::1\])(:|\/|$)/i.test(gateway.base_http_url);
}

function gatewayPreference(gateway: GatewayView): number {
  return (
    (gateway.connected ? 4 : 0) +
    (gateway.conduit_plugin_available ? 2 : 0) +
    (isLoopbackGateway(gateway) ? 0 : 1)
  );
}

/**
 * Collapse gateway aliases that point at one Hermes backend (`instance_id`).
 * The representative prefers a connected, Conduit-capable, non-loopback alias so a
 * remote `yumeko` endpoint is shown instead of its `localhost` twin.
 */
export function dedupeGateways(gateways: GatewayView[]): GatewayView[] {
  const byIdentity = new Map<string, GatewayView>();
  for (const gateway of gateways) {
    const key = gateway.instance_id || gateway.gateway_id;
    const existing = byIdentity.get(key);
    if (!existing || gatewayPreference(gateway) > gatewayPreference(existing)) {
      byIdentity.set(key, gateway);
    }
  }
  const deduped = Array.from(byIdentity.values());

  // A loopback endpoint is the local transport for the machine's own Hermes; a single remote
  // endpoint is its public surface. When only the loopback is reachable, show that one public
  // name instead of a separate "Local Hermes" and an "offline" twin pointing at the same chats.
  if (deduped.length === 2) {
    const local = deduped.find(isLoopbackGateway);
    const remote = deduped.find((gateway) => !isLoopbackGateway(gateway));
    if (local?.connected && remote && !remote.connected && !remote.instance_id) {
      return [
        {
          ...local,
          display_name: `${remote.display_name} · local`,
          instance_id: local.instance_id || remote.instance_id,
        },
      ];
    }
  }
  return deduped;
}
