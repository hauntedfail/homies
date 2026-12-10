import { describe, expect, it } from "vitest";
import type { GatewayView } from "../types/core";
import { dedupeGateways } from "../utils/gateways";

function gateway(overrides: Partial<GatewayView> & { gateway_id: string }): GatewayView {
  return {
    display_name: overrides.gateway_id,
    base_http_url: "https://example.test",
    auth_mode: "auto",
    connected: false,
    connecting: false,
    profile_avatars: {},
    rooms_setup_ready: false,
    identity_words: [],
    links: [],
    ...overrides,
  } as GatewayView;
}

describe("dedupeGateways", () => {
  it("keeps the remote alias when both aliases of one instance are connected", () => {
    const result = dedupeGateways([
      gateway({
        gateway_id: "local",
        instance_id: "inst-1",
        connected: true,
        base_http_url: "http://127.0.0.1:9120",
      }),
      gateway({ gateway_id: "yumeko", instance_id: "inst-1", connected: true }),
    ]);
    expect(result).toHaveLength(1);
    expect(result[0].gateway_id).toBe("yumeko");
  });

  it("presents one local-backed remote name while the remote is offline", () => {
    const result = dedupeGateways([
      gateway({
        gateway_id: "local",
        instance_id: "inst-1",
        connected: true,
        base_http_url: "http://127.0.0.1:9120",
      }),
      gateway({ gateway_id: "yumeko", display_name: "Yumeko", connected: false }),
    ]);
    expect(result).toHaveLength(1);
    expect(result[0].gateway_id).toBe("local");
    expect(result[0].display_name).toBe("Yumeko · local");
    expect(result[0].connected).toBe(true);
  });

  it("does not merge two unrelated instances", () => {
    const result = dedupeGateways([
      gateway({
        gateway_id: "local",
        instance_id: "inst-1",
        connected: true,
        base_http_url: "http://127.0.0.1:9120",
      }),
      gateway({ gateway_id: "other", instance_id: "inst-2", connected: false }),
    ]);
    expect(result.map((gw) => gw.gateway_id)).toEqual(["local", "other"]);
  });
});
