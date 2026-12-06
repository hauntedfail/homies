import { MOCK_PHOTO_ARCHITECTURAL } from "../assets/mockMedia";
import type { AppStateSnapshot, CoreCommand, CoreEvent, Message } from "../types/core";

export function applyMockMediaCommand(
  snapshot: AppStateSnapshot,
  messagesByChat: Record<number, Message[]>,
  command: CoreCommand,
  allocId: () => number,
  emit: (event: CoreEvent) => void,
  emitState: () => void,
): boolean {
  switch (command.command) {
    case "download_media": {
      const map = (snapshot.media_files ??= {});
      const key = String(command.file_id);
      const existing = map[key];
      const isSecret = snapshot.chats.some((c) => c.id === command.chat_id && c.is_secret);
      const updated = {
        file_id: command.file_id,
        local_path: isSecret ? null : (existing?.local_path ?? MOCK_PHOTO_ARCHITECTURAL),
        vault_media_id: isSecret
          ? (existing?.vault_media_id ?? `secret-${command.chat_id}-file-${command.file_id}`)
          : null,
        mime_type: command.mime_type ?? existing?.mime_type ?? "image/svg+xml",
        size: existing?.size ?? 65536,
        downloaded_size: existing?.size ?? 65536,
        is_downloading_active: false,
        is_downloading_completed: true,
      };
      map[key] = updated;
      emit({ event: "media_updated", file: updated });
      return true;
    }
    case "cancel_media_download": {
      const map = (snapshot.media_files ??= {});
      const existing = map[String(command.file_id)];
      if (existing) {
        existing.is_downloading_active = false;
        emit({ event: "media_updated", file: existing });
      }
      return true;
    }
    case "send_media": {
      const fileId = allocId();
      const map = (snapshot.media_files ??= {});
      map[String(fileId)] = {
        file_id: fileId,
        local_path: command.local_path,
        vault_media_id: null,
        mime_type:
          command.kind === "photo"
            ? "image/png"
            : command.kind === "video"
              ? "video/mp4"
              : "application/octet-stream",
        size: 48000,
        downloaded_size: 48000,
        is_downloading_active: false,
        is_downloading_completed: true,
      };
      const caption = { text: command.caption ?? "", entities: [] };
      const content: Message["content"] =
        command.kind === "photo"
          ? { kind: "photo", file_id: fileId, caption, has_spoiler: false }
          : command.kind === "video"
            ? { kind: "video", file_id: fileId, duration: 0, caption, has_spoiler: false }
            : {
                kind: "document",
                file_id: fileId,
                file_name: command.local_path.split(/[\\/]/).pop() ?? "attachment",
                mime_type: "application/octet-stream",
                caption,
              };
      const msg: Message = {
        id: allocId(),
        chat_id: command.chat_id,
        message_thread_id: command.message_thread_id ?? 0,
        sender: { kind: "user", user_id: 101 },
        is_outgoing: true,
        date: Math.floor(Date.now() / 1000),
        edit_date: 0,
        reply_to_message_id: command.reply_to_message_id ?? null,
        content,
        reply_markup: null,
        reactions: [],
      };
      const list = (messagesByChat[command.chat_id] ??= []);
      list.push(msg);
      if (snapshot.open_chat_id === command.chat_id) {
        snapshot.open_chat_messages = [...list];
      }
      emitState();
      return true;
    }
    default:
      return false;
  }
}
