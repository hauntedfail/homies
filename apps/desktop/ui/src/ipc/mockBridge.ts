import type {
  AppStateSnapshot,
  CoreCommand,
  CoreEvent,
  UnifiedConversationSummary,
  UnifiedMessage,
} from "../types/core";
import type { CoreBridge } from "./bridge";
import { createInitialMockData } from "./mockData";

export class MockCoreBridge implements CoreBridge {
  private snapshot: AppStateSnapshot;
  private messagesByConv: Record<string, UnifiedMessage[]>;
  private listeners = new Set<(event: CoreEvent) => void>();
  public readonly dispatchedCommands: CoreCommand[] = [];
  private seq = 100;

  constructor(initial?: AppStateSnapshot) {
    const bundle = createInitialMockData();
    this.snapshot = initial ? structuredClone(initial) : bundle.snapshot;
    this.messagesByConv = bundle.messagesByConv;
    if (!initial && this.snapshot.open_conversation_id) {
      this.snapshot.open_messages = this.messagesByConv[this.snapshot.open_conversation_id] ?? [];
    }
  }

  async getSnapshot(): Promise<AppStateSnapshot> {
    return structuredClone(this.snapshot);
  }

  subscribe(listener: (event: CoreEvent) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private emit(event: CoreEvent): void {
    for (const listener of this.listeners) {
      listener(structuredClone(event));
    }
  }

  private emitState(): void {
    const openId = this.snapshot.open_conversation_id ?? null;
    this.snapshot.open_messages = openId ? (this.messagesByConv[openId] ?? []) : [];
    this.snapshot.health.connected_gateways = this.snapshot.gateways.filter((g) => g.connected).length;
    this.snapshot.health.total_gateways = this.snapshot.gateways.length;
    this.snapshot.health.active_groups = this.snapshot.conversations.filter(
      (c) => c.kind === "group",
    ).length;
    this.snapshot.health.pending_waiting = this.snapshot.waiting_items.length;
    this.emit({ event: "state_updated", snapshot: this.snapshot });
  }

  async dispatch(command: CoreCommand): Promise<void> {
    this.dispatchedCommands.push(structuredClone(command));
    if (this.snapshot.locked && command.command !== "unlock_with_passcode") {
      throw new Error("Homies is locked");
    }

    switch (command.command) {
      case "lock_app":
        this.snapshot.locked = true;
        this.emitState();
        return;
      case "unlock_with_passcode":
        this.snapshot.locked = false;
        this.emitState();
        return;
      case "set_passcode":
        this.emitState();
        return;
      case "register_gateway": {
        const gw = {
          gateway_id: command.endpoint.id,
          display_name: command.endpoint.display_name,
          base_http_url: command.endpoint.base_http_url,
          auth_mode: command.endpoint.auth_mode,
          username: command.endpoint.username ?? null,
          role_tag: command.endpoint.role_tag ?? null,
          accent_color: command.endpoint.accent_color ?? "#3390EC",
          cf_access_client_id: command.endpoint.cf_access_client_id ?? null,
          enabled: command.endpoint.enabled,
          connected: command.endpoint.enabled,
          connecting: false,
          server_version: "0.24.0",
          authenticated_user: command.endpoint.username ?? "local",
          conduit_plugin_available: true,
          rooms_supported: true,
          rooms_setup_ready: true,
          identity_words: ["north", "oak", "pine", "quartz"],
          profiles: [{ name: "default", display_name: command.endpoint.display_name, active: true }],
          seatable_profiles: ["default"],
          links: [],
          direct_chat_count: 0,
          group_count: 0,
          waiting_count: 0,
        };
        const idx = this.snapshot.gateways.findIndex((g) => g.gateway_id === gw.gateway_id);
        if (idx >= 0) this.snapshot.gateways[idx] = gw;
        else this.snapshot.gateways.push(gw);
        this.emitState();
        return;
      }
      case "import_conduit_uri": {
        const parsed = new URL(command.uri.replace("conduit://", "https://"));
        const target = parsed.searchParams.get("url") ?? "https://node.example";
        const username = parsed.searchParams.get("username");
        const id = command.gateway_id?.trim() || "imported-gw";
        await this.dispatch({
          command: "register_gateway",
          endpoint: {
            id,
            display_name: command.display_name?.trim() || id,
            base_http_url: target,
            enabled: true,
            auth_mode: username ? "password" : "auto",
            username,
          },
          secret: parsed.searchParams.get("password") ?? "",
        });
        return;
      }
      case "remove_gateway":
        this.snapshot.gateways = this.snapshot.gateways.filter(
          (g) => g.gateway_id !== command.gateway_id,
        );
        this.emitState();
        return;
      case "connect_gateway":
      case "disconnect_gateway":
        this.snapshot.gateways = this.snapshot.gateways.map((g) =>
          g.gateway_id === command.gateway_id
            ? { ...g, connected: command.command === "connect_gateway" }
            : g,
        );
        this.emitState();
        return;
      case "auto_import_local": {
        if (!this.snapshot.gateways.some((g) => g.gateway_id === "yumeko")) {
          this.snapshot.gateways.push({
            gateway_id: "yumeko",
            display_name: "Yumeko",
            base_http_url: "https://yumeko.haunted.fail",
            auth_mode: "password",
            username: "vvx",
            role_tag: "Conduit.app",
            accent_color: "#3390EC",
            cf_access_client_id: null,
            enabled: false,
            connected: false,
            connecting: false,
            server_version: null,
            authenticated_user: null,
            conduit_plugin_available: false,
            rooms_supported: false,
            rooms_setup_ready: false,
            identity_words: [],
            profiles: [],
            seatable_profiles: [],
            links: [],
            direct_chat_count: 0,
            group_count: 0,
            waiting_count: 0,
            last_error: "Imported from Conduit.app — enter password or token to connect.",
          });
        }
        this.emitState();
        return;
      }
      case "update_gateway_secret": {
        this.snapshot.gateways = this.snapshot.gateways.map((g) =>
          g.gateway_id === command.gateway_id
            ? {
                ...g,
                enabled: true,
                connected: true,
                last_error: null,
                server_version: g.server_version ?? "0.24.0",
                authenticated_user: g.username ?? "local",
              }
            : g,
        );
        this.emitState();
        return;
      }
      case "open_conversation":
        this.snapshot.open_conversation_id = command.conversation_id;
        this.emitState();
        return;
      case "create_direct_chat": {
        const id = `dm:${command.gateway_id}:sess-${++this.seq}`;
        const gw = this.snapshot.gateways.find((g) => g.gateway_id === command.gateway_id);
        const conv: UnifiedConversationSummary = {
          id,
          kind: "direct",
          title: command.title?.trim() || `${gw?.display_name ?? command.gateway_id} Chat`,
          gateway_id: command.gateway_id,
          gateway_labels: [gw?.display_name ?? command.gateway_id],
          participating_gateway_ids: [command.gateway_id],
          profile: command.profile ?? "default",
          model: command.model ?? null,
          reasoning_effort: command.reasoning_effort ?? null,
          session_id: `sess-${this.seq}`,
          is_own_fleet: true,
          member_count: 1,
          members: [],
          working: false,
          blocked: false,
          last_message_preview: "New conversation",
          last_message_date: Math.floor(Date.now() / 1000),
          unread_count: 0,
          waiting_count: 0,
          is_pinned: false,
          is_archived: false,
          latest_seq: 0,
        };
        this.snapshot.conversations.unshift(conv);
        this.messagesByConv[id] = [];
        this.snapshot.open_conversation_id = id;
        this.emitState();
        return;
      }
      case "send_message": {
        const list = this.messagesByConv[command.conversation_id] ?? [];
        const msg: UnifiedMessage = {
          id: `mock-msg-${++this.seq}`,
          conversation_id: command.conversation_id,
          seq: list.length + 1,
          role: "user",
          sender_name: "You",
          is_outgoing: true,
          text: command.text,
          tool_events: [],
          timestamp: Math.floor(Date.now() / 1000),
          delivery_status: "delivered",
          event_kind: "message.user",
        };
        this.messagesByConv[command.conversation_id] = [...list, msg];
        this.snapshot.conversations = this.snapshot.conversations.map((c) =>
          c.id === command.conversation_id
            ? {
                ...c,
                last_message_preview: command.text,
                draft_text: null,
                latest_seq: msg.seq,
                model: command.model ?? c.model ?? null,
                reasoning_effort: command.reasoning_effort ?? c.reasoning_effort ?? null,
              }
            : c,
        );
        this.emitState();
        return;
      }
      case "set_session_config": {
        this.snapshot.conversations = this.snapshot.conversations.map((c) => {
          if (c.id !== command.conversation_id) return c;
          const nextEffort =
            command.reasoning_effort !== undefined
              ? command.reasoning_effort || null
              : c.reasoning_effort ?? null;
          return {
            ...c,
            model: command.model ?? c.model ?? null,
            provider: command.provider ?? c.provider ?? null,
            reasoning_effort: nextEffort,
          };
        });
        this.emitState();
        return;
      }
      case "set_conversation_draft":
        this.snapshot.conversations = this.snapshot.conversations.map((c) =>
          c.id === command.conversation_id ? { ...c, draft_text: command.text || null } : c,
        );
        this.emitState();
        return;
      case "toggle_pin_conversation":
        this.snapshot.conversations = this.snapshot.conversations.map((c) =>
          c.id === command.conversation_id ? { ...c, is_pinned: command.is_pinned } : c,
        );
        this.emitState();
        return;
      case "toggle_archive_conversation":
        this.snapshot.conversations = this.snapshot.conversations.map((c) =>
          c.id === command.conversation_id ? { ...c, is_archived: command.is_archived } : c,
        );
        this.emitState();
        return;
      case "create_group": {
        const roomId = `conduit-grp-${++this.seq}`;
        const convId = `room:${roomId}`;
        const labels = Array.from(new Set(command.members.map((m) => m.gateway_id)));
        const conv: UnifiedConversationSummary = {
          id: convId,
          kind: "group",
          title: command.name,
          gateway_id: command.host_gateway_id,
          gateway_labels: labels,
          participating_gateway_ids: labels,
          room_id: roomId,
          transport: "host_rpc",
          is_own_fleet: Boolean(command.mark_own_fleet),
          member_count: command.members.length,
          members: command.members.map((m, i) => ({
            member_id: `m-${i}`,
            handle: m.handle,
            display_name: m.display_name,
            profile: m.profile,
            gateway_id: m.gateway_id,
            gateway_label: m.gateway_id,
            is_host_member: m.gateway_id === command.host_gateway_id,
            is_own_gateway: Boolean(command.mark_own_fleet),
            status: "in",
          })),
          working: false,
          blocked: false,
          last_message_preview: "Group created",
          last_message_date: Math.floor(Date.now() / 1000),
          unread_count: 0,
          waiting_count: 0,
          is_pinned: false,
          is_archived: false,
          latest_seq: 0,
        };
        this.snapshot.conversations.unshift(conv);
        this.messagesByConv[convId] = [];
        this.snapshot.open_conversation_id = convId;
        this.snapshot.group_creation = {
          in_progress: false,
          step: "Ready",
          detail: `Group '${command.name}' is live`,
          error: null,
          created_room_id: roomId,
        };
        this.emitState();
        return;
      }
      case "rename_group":
        this.snapshot.conversations = this.snapshot.conversations.map((c) =>
          c.room_id === command.room_id ? { ...c, title: command.name } : c,
        );
        this.emitState();
        return;
      case "disband_group":
        this.snapshot.conversations = this.snapshot.conversations.filter(
          (c) => c.room_id !== command.room_id,
        );
        this.emitState();
        return;
      case "respond_waiting": {
        const target = this.snapshot.waiting_items.find((w) => w.id === command.item_id);
        this.snapshot.waiting_items = this.snapshot.waiting_items.filter(
          (w) => w.id !== command.item_id,
        );
        if (target?.conversation_id) {
          this.snapshot.conversations = this.snapshot.conversations.map((c) =>
            c.id === target.conversation_id
              ? {
                  ...c,
                  waiting_count: Math.max(0, c.waiting_count - 1),
                  blocked: Math.max(0, c.waiting_count - 1) > 0,
                  live_status_label: Math.max(0, c.waiting_count - 1) > 0 ? c.live_status_label : null,
                }
              : c,
          );
        }
        this.emitState();
        return;
      }
      case "tail_subagent":
        this.emit({
          event: "subagent_tail_received",
          gateway_id: command.gateway_id,
          subagent_id: command.subagent_id,
          tail: { lines: ["Running clippy checks", "All targets clean"] },
        });
        return;
      default:
        this.emitState();
    }
  }
}
