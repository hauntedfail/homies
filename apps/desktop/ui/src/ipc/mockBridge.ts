import {
  MOCK_PHOTO_ARCHITECTURAL,
  MOCK_SECRET_VAULT_BYTES_BY_ID,
} from "../assets/mockMedia";
import type { CoreBridge } from "./bridge";
import { applyMockAgentCommand } from "./mockAgentHandlers";
import { createInitialMockData } from "./mockData";
import { applyMockMediaCommand } from "./mockMediaHandlers";
import type { AppStateSnapshot, CoreCommand, CoreEvent, Message } from "../types/core";

export class MockCoreBridge implements CoreBridge {
  private snapshot: AppStateSnapshot;
  private messagesByChat: Record<number, Message[]>;
  private listeners = new Set<(event: CoreEvent) => void>();
  public readonly dispatchedCommands: CoreCommand[] = [];
  public readonly openedWindows: Array<{ chatId: number; title: string; label: string }> = [];
  public windowAlwaysOnTop = false;
  public mainWindowFocusCount = 0;
  private nextMsgId = 9500;
  private nextTopicId = 300;
  private nextSecretId = 80;

  constructor(initialOverride?: Partial<AppStateSnapshot>) {
    const bundle = createInitialMockData();
    this.snapshot = { ...bundle.snapshot, ...initialOverride };
    this.messagesByChat = bundle.messagesByChat;
  }

  async getSnapshot(): Promise<AppStateSnapshot> {
    return structuredClone(this.snapshot);
  }

  async resolveMediaUrl(localPath: string): Promise<string> {
    return localPath;
  }

  async readSecretMedia(_chatId: number, mediaId: string, _mimeType: string): Promise<string> {
    return MOCK_SECRET_VAULT_BYTES_BY_ID[mediaId] ?? MOCK_PHOTO_ARCHITECTURAL;
  }

  async openChatWindow(chatId: number, title: string): Promise<string> {
    const label = chatId < 0 ? `chat-n${Math.abs(chatId)}` : `chat-${chatId}`;
    this.openedWindows.push({ chatId, title, label });
    if (typeof window !== "undefined" && typeof window.open === "function" && !navigator.userAgent.includes("jsdom")) {
      const target = new URL(window.location.href);
      target.searchParams.set("window", "chat");
      target.searchParams.set("chatId", String(chatId));
      window.open(target.toString(), label, "width=540,height=740,menubar=no,toolbar=no,location=no,status=no");
    }
    return label;
  }

  async setWindowAlwaysOnTop(alwaysOnTop: boolean): Promise<void> {
    this.windowAlwaysOnTop = alwaysOnTop;
  }

  async focusMainWindow(): Promise<void> {
    this.mainWindowFocusCount += 1;
  }

  subscribe(listener: (event: CoreEvent) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  emit(event: CoreEvent): void {
    for (const listener of this.listeners) {
      listener(structuredClone(event));
    }
  }

  async dispatch(command: CoreCommand): Promise<void> {
    this.dispatchedCommands.push(structuredClone(command));
    if (applyMockAgentCommand(this.snapshot, command, (ev) => this.emit(ev))) {
      return;
    }
    if (
      applyMockMediaCommand(
        this.snapshot,
        this.messagesByChat,
        command,
        () => this.nextMsgId++,
        (ev) => this.emit(ev),
        () => this.emitState(),
      )
    ) {
      return;
    }
    switch (command.command) {
      case "get_snapshot":
        this.emit({ event: "state_updated", snapshot: this.snapshot });
        return;
      case "lock_app":
        this.snapshot.locked = true;
        this.emitState();
        return;
      case "unlock_with_passcode":
        this.snapshot.locked = false;
        this.emitState();
        return;
      case "add_proxy":
        this.snapshot.health.proxy_active = command.proxy.enabled;
        this.emitState();
        return;
      case "set_kill_switch":
        this.snapshot.health.kill_switch_enabled = command.enabled;
        this.snapshot.health.telegram_state = command.enabled ? "waiting_for_network" : "ready";
        this.snapshot.health.telegram_connected = !command.enabled;
        this.emitState();
        return;
      case "add_account": {
        const id = command.account_id ?? `acc-${this.snapshot.accounts.length + 1}`;
        this.snapshot.accounts.forEach((a) => {
          a.is_active = false;
        });
        this.snapshot.accounts.push({
          id,
          display_name: command.display_name,
          phone_hint: command.phone_hint ?? null,
          auth_state: { state: "wait_phone_number" },
          connection_state: "ready",
          is_active: true,
        });
        this.snapshot.active_account_id = id;
        this.emitState();
        return;
      }
      case "switch_account":
        this.snapshot.active_account_id = command.account_id;
        this.snapshot.accounts = this.snapshot.accounts.map((a) => ({
          ...a,
          is_active: a.id === command.account_id,
        }));
        this.emit({ event: "account_switched", account_id: command.account_id });
        this.emitState();
        return;
      case "request_qr_login":
        this.updateActiveAuth({
          state: "wait_other_device_confirmation",
          link: "tg://login?token=HOMIES-QR-PREVIEW-TOKEN",
        });
        return;
      case "set_auth_phone":
        this.updateActiveAuth({ state: "wait_code" });
        return;
      case "submit_auth_code":
        this.updateActiveAuth({
          state: "wait_password",
          password_hint: "vault-pass",
          has_recovery_email_address: true,
        });
        return;
      case "submit_auth_password":
        this.updateActiveAuth({ state: "ready" });
        return;
      case "logout":
        this.updateActiveAuth({ state: "wait_phone_number" });
        return;
      case "select_folder":
        this.snapshot.selected_chat_list = command.chat_list;
        this.emitState();
        return;
      case "open_chat": {
        this.snapshot.open_chat_id = command.chat_id;
        const msgs = this.messagesByChat[command.chat_id] ?? [];
        this.snapshot.open_chat_messages = msgs;
        this.snapshot.open_chat_oldest_message_id = msgs[0]?.id ?? null;
        this.snapshot.open_chat_has_more = msgs.length > 0;
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.unread_count = 0;
        this.emitState();
        return;
      }
      case "toggle_pin_chat": {
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.is_pinned = command.is_pinned;
        this.emitState();
        return;
      }
      case "toggle_archive_chat": {
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.is_archived = command.archive;
        this.emitState();
        return;
      }
      case "set_chat_mute": {
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.mute_for = command.mute_for;
        this.emitState();
        return;
      }
      case "set_chat_auto_delete_time": {
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.message_auto_delete_time = command.ttl;
        this.emitState();
        return;
      }
      case "inspect_secret_chat_fingerprint": {
        const fp = this.snapshot.secret_fingerprints[String(command.secret_chat_id)];
        if (fp) {
          this.emit({
            event: "secret_fingerprint_ready",
            secret_chat_id: command.secret_chat_id,
            fingerprint: fp,
          });
        }
        return;
      }
      case "create_secret_chat": {
        const secretId = this.nextSecretId++;
        const chatId = 2000 + secretId;
        this.snapshot.secret_chats.push({
          id: secretId,
          user_id: command.user_id,
          state: "ready",
          is_outbound: true,
          key_hash: "NEWKEYHASH99887766",
          layer: 184,
        });
        this.snapshot.secret_fingerprints[String(secretId)] = {
          hex_grouped: "11AA 22BB 33CC 44DD 55EE 66FF 7700 8899",
          grid_4x4: [
            [1, 0, 2, 3],
            [0, 2, 3, 1],
            [2, 3, 1, 0],
            [3, 1, 0, 2],
          ],
          key_byte_len: 16,
          single_device_notice:
            "Secret Chats are end-to-end encrypted and strictly bound to this single device.",
        };
        this.snapshot.chats.unshift({
          id: chatId,
          chat_type: { kind: "secret", secret_chat_id: secretId, user_id: command.user_id },
          title: `Secret Peer #${command.user_id}`,
          unread_count: 0,
          last_message_preview: "End-to-end encrypted session established",
          last_message_date: Math.floor(Date.now() / 1000),
          is_pinned: false,
          is_archived: false,
          mute_for: 0,
          message_auto_delete_time: 0,
          view_as_topics: false,
          is_secret: true,
          secret_chat_id: secretId,
          positions: [{ list: { kind: "main" }, order: 600, is_pinned: false }],
          draft_text: null,
        });
        this.messagesByChat[chatId] = [];
        this.snapshot.open_chat_id = chatId;
        this.snapshot.open_chat_messages = [];
        this.emitState();
        return;
      }
      case "close_secret_chat": {
        const sc = this.snapshot.secret_chats.find((s) => s.id === command.secret_chat_id);
        if (sc) sc.state = "closed";
        this.emitState();
        return;
      }
      case "send_text": {
        const msg: Message = {
          id: this.nextMsgId++,
          chat_id: command.chat_id,
          message_thread_id: command.message_thread_id ?? 0,
          sender: { kind: "user", user_id: 101 },
          is_outgoing: true,
          date: Math.floor(Date.now() / 1000),
          edit_date: 0,
          reply_to_message_id: command.reply_to_message_id ?? null,
          content: {
            kind: "text",
            text: { text: command.text, entities: command.entities ?? [] },
          },
          reply_markup: null,
          reactions: [],
        };
        const list = this.messagesByChat[command.chat_id] ?? [];
        list.push(msg);
        this.messagesByChat[command.chat_id] = list;
        if (this.snapshot.open_chat_id === command.chat_id) {
          this.snapshot.open_chat_messages = [...list];
        }
        const chat = this.snapshot.chats.find((c) => c.id === command.chat_id);
        if (chat) chat.last_message_preview = command.text;
        this.emitState();
        return;
      }
      case "edit_message": {
        const list = this.messagesByChat[command.chat_id] ?? [];
        const target = list.find((m) => m.id === command.message_id);
        if (target && target.content.kind === "text") {
          target.content = {
            kind: "text",
            text: { text: command.text, entities: command.entities ?? [] },
          };
          target.edit_date = Math.floor(Date.now() / 1000);
        }
        if (this.snapshot.open_chat_id === command.chat_id) {
          this.snapshot.open_chat_messages = [...list];
        }
        this.emitState();
        return;
      }
      case "delete_messages": {
        const drop = new Set(command.message_ids);
        const next = (this.messagesByChat[command.chat_id] ?? []).filter((m) => !drop.has(m.id));
        this.messagesByChat[command.chat_id] = next;
        if (this.snapshot.open_chat_id === command.chat_id) {
          this.snapshot.open_chat_messages = [...next];
        }
        this.emitState();
        return;
      }
      case "toggle_reaction": {
        const list = this.messagesByChat[command.chat_id] ?? [];
        const msg = list.find((m) => m.id === command.message_id);
        if (msg) {
          const existing = msg.reactions.find((r) => r.emoji === command.emoji);
          if (existing) {
            existing.is_chosen = command.add;
            existing.total_count = Math.max(0, existing.total_count + (command.add ? 1 : -1));
            msg.reactions = msg.reactions.filter((r) => r.total_count > 0);
          } else if (command.add) {
            msg.reactions.push({ emoji: command.emoji, total_count: 1, is_chosen: true });
          }
        }
        if (this.snapshot.open_chat_id === command.chat_id) {
          this.snapshot.open_chat_messages = [...list];
        }
        this.emitState();
        return;
      }
      case "vote_poll": {
        const list = this.messagesByChat[command.chat_id] ?? [];
        const msg = list.find((m) => m.id === command.message_id);
        if (msg && msg.content.kind === "poll") {
          const chosen = new Set(command.option_ids);
          msg.content.poll.options = msg.content.poll.options.map((opt, idx) => ({
            ...opt,
            is_chosen: chosen.has(idx),
            voter_count: chosen.has(idx) ? opt.voter_count + 1 : opt.voter_count,
          }));
          msg.content.poll.total_voter_count += 1;
        }
        if (this.snapshot.open_chat_id === command.chat_id) {
          this.snapshot.open_chat_messages = [...list];
        }
        this.emitState();
        return;
      }
      case "create_forum_topic": {
        const key = String(command.chat_id);
        const existing = this.snapshot.topics[key] ?? [];
        const topic = {
          chat_id: command.chat_id,
          message_thread_id: this.nextTopicId++,
          name: command.name,
          is_general: false,
          is_closed: false,
          is_pinned: false,
          is_hidden: false,
          is_deleted: false,
        };
        this.snapshot.topics[key] = [...existing, topic];
        this.emit({ event: "topic_updated", chat_id: command.chat_id, topic });
        this.emitState();
        return;
      }
      case "edit_forum_topic": {
        const list = this.snapshot.topics[String(command.chat_id)] ?? [];
        const target = list.find((t) => t.message_thread_id === command.message_thread_id);
        if (target) target.name = command.name;
        this.emitState();
        return;
      }
      case "toggle_topic_closed": {
        const list = this.snapshot.topics[String(command.chat_id)] ?? [];
        const target = list.find((t) => t.message_thread_id === command.message_thread_id);
        if (target) target.is_closed = command.is_closed;
        this.emitState();
        return;
      }
      case "delete_forum_topic": {
        if (command.message_thread_id === 1) return;
        const key = String(command.chat_id);
        this.snapshot.topics[key] = (this.snapshot.topics[key] ?? []).filter(
          (t) => t.message_thread_id !== command.message_thread_id,
        );
        this.emitState();
        return;
      }
      case "view_sponsored_message": {
        const key = String(command.chat_id);
        const list = this.snapshot.sponsored_messages[key] ?? [];
        const target = list.find((s) => s.message.message_id === command.message_id);
        if (target) target.viewed = true;
        this.emitState();
        return;
      }
      default:
        this.emit({
          event: "command_ack",
          command: command.command,
          correlation_id: "mock-ack",
          detail: {},
        });
    }
  }

  private updateActiveAuth(state: AppStateSnapshot["accounts"][number]["auth_state"]): void {
    const active = this.snapshot.accounts.find((a) => a.is_active) ?? this.snapshot.accounts[0];
    if (active) {
      active.auth_state = state;
      this.emit({ event: "auth_state_changed", account_id: active.id, state });
    }
    this.emitState();
  }

  private emitState(): void {
    this.emit({ event: "state_updated", snapshot: this.snapshot });
  }
}
