//! Media download, Secret Chat automatic vault ingestion, decrypted reads, and media sending.

use std::path::Path;

use homies_tdlib::{ChatType, FormattedText, TdTransport};

use crate::dto::{CoreEvent, MediaFileView, MediaSendKind};
use crate::engine::HomiesEngine;
use crate::error::CoreResult;

impl<T: TdTransport + 'static> HomiesEngine<T> {
    /// Decrypts a vaulted Secret Chat media blob directly into memory without touching disk.
    pub fn read_secret_media(&self, chat_id: i64, media_id: &str) -> CoreResult<Vec<u8>> {
        self.media_guard.read_secret_media(chat_id, media_id)
    }

    pub(crate) async fn handle_download_media(
        &self,
        chat_id: i64,
        file_id: i32,
        mime_type: Option<String>,
    ) -> CoreResult<CoreEvent> {
        let info = match self.td_client.download_file(file_id, 16, 0, 0, true).await {
            Ok(info) => info,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };

        let is_secret = {
            let state = self.state.read().await;
            state
                .chats
                .get(&chat_id)
                .is_some_and(|c| matches!(c.chat.chat_type, ChatType::Secret { .. }))
        };

        let local_path_clean = info.local_path.clone().filter(|p| !p.is_empty());
        let mut view = MediaFileView {
            file_id: info.id,
            local_path: local_path_clean.clone(),
            vault_media_id: None,
            mime_type: mime_type.clone(),
            size: info.size,
            downloaded_size: info.downloaded_size,
            is_downloading_active: info.is_downloading_active,
            is_downloading_completed: info.is_downloading_completed,
        };

        if is_secret && info.is_downloading_completed {
            if let Some(path_str) = local_path_clean {
                let media_id = format!("secret-{chat_id}-file-{file_id}");
                let mime = mime_type.unwrap_or_else(|| "application/octet-stream".to_string());
                let entry = self.media_guard.ingest_secret_file(
                    chat_id,
                    &media_id,
                    &mime,
                    Path::new(&path_str),
                )?;
                let _ = self.td_client.delete_file(file_id).await;
                view.local_path = None;
                view.vault_media_id = Some(entry.media_id);
                view.mime_type = Some(mime);
            }
        }

        {
            let mut state = self.state.write().await;
            state.media_files.insert(file_id, view.clone());
        }
        let ev = CoreEvent::MediaUpdated { file: view };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_cancel_media_download(&self, file_id: i32) -> CoreResult<CoreEvent> {
        if let Err(err) = self.td_client.cancel_download_file(file_id, false).await {
            return Err(self.fail_telegram(None, err).await);
        }
        let view = {
            let mut state = self.state.write().await;
            let entry = state.media_files.entry(file_id).or_insert(MediaFileView {
                file_id,
                local_path: None,
                vault_media_id: None,
                mime_type: None,
                size: 0,
                downloaded_size: 0,
                is_downloading_active: false,
                is_downloading_completed: false,
            });
            entry.is_downloading_active = false;
            entry.clone()
        };
        let ev = CoreEvent::MediaUpdated { file: view };
        self.emit(ev.clone());
        Ok(ev)
    }

    pub(crate) async fn handle_send_media(
        &self,
        chat_id: i64,
        kind: MediaSendKind,
        local_path: String,
        caption: String,
        reply_to_message_id: Option<i64>,
        message_thread_id: i64,
    ) -> CoreResult<CoreEvent> {
        let effective_thread = {
            let state = self.state.read().await;
            if state.topics.is_degraded_flat_mode(chat_id) {
                0
            } else {
                message_thread_id
            }
        };
        let media_kind = match kind {
            MediaSendKind::Photo => "photo",
            MediaSendKind::Video => "video",
            MediaSendKind::Document => "document",
        };
        let caption_fmt = FormattedText {
            text: caption,
            entities: Vec::new(),
        };

        let message = match self
            .td_client
            .send_media_message(
                chat_id,
                effective_thread,
                reply_to_message_id,
                media_kind,
                &local_path,
                &caption_fmt,
            )
            .await
        {
            Ok(msg) => msg,
            Err(err) => return Err(self.fail_telegram(Some(chat_id), err).await),
        };

        let events = self
            .apply_td_update_and_emit(homies_tdlib::TdUpdate::NewMessage(message.clone()))
            .await;
        if let Some(ev) = events
            .into_iter()
            .find(|e| matches!(e, CoreEvent::MessagesUpdated { .. }))
        {
            Ok(ev)
        } else {
            Ok(self.emit_ack(
                "send_media",
                serde_json::json!({ "chat_id": chat_id, "message_id": message.id }),
            ))
        }
    }
}
