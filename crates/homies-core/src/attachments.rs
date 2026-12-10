//! Attachment backend foundation: outgoing files are written to the app media cache and handed
//! to the gateway by path; cached images are read back as data URLs for display.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use uuid::Uuid;

use crate::dto_commands::{AttachmentInput, CoreEvent};
use crate::dto_views::AttachmentView;
use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};

/// Largest total decoded size of the attachments of one message.
pub(crate) const MAX_SEND_TOTAL_BYTES: usize = 25 * 1024 * 1024;
/// Largest file `ReadAttachment` returns.
pub(crate) const MAX_READ_BYTES: u64 = 20 * 1024 * 1024;
const MAX_ATTACHMENTS_PER_MESSAGE: usize = 16;
const MAX_FILE_NAME_CHARS: usize = 96;
const MEDIA_CACHE_DIR: &str = "media-cache";
/// Directories under the app data dir that `ReadAttachment` may read from.
const READABLE_DIRS: [&str; 3] = [MEDIA_CACHE_DIR, "tdlib", "media"];

fn invalid(message: impl Into<String>) -> CoreError {
    CoreError::InvalidCommand(message.into())
}

/// Reduce a client-supplied file name to a safe single path component. Names that try to
/// address another directory are rejected instead of being silently rewritten.
pub(crate) fn sanitize_file_name(name: &str) -> CoreResult<String> {
    let trimmed = name.trim();
    if trimmed.contains(['/', '\\', '\0']) || trimmed == "." || trimmed == ".." {
        return Err(invalid("attachment name must not contain a path"));
    }
    let cleaned: String = trimmed
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.');
    if cleaned.is_empty() {
        return Ok("attachment".to_string());
    }
    let count = cleaned.chars().count();
    if count <= MAX_FILE_NAME_CHARS {
        return Ok(cleaned.to_string());
    }
    // Keep the tail so the extension survives truncation.
    Ok(cleaned.chars().skip(count - MAX_FILE_NAME_CHARS).collect())
}

fn normalize_mime(mime: &str) -> CoreResult<String> {
    let mime = mime.trim().to_ascii_lowercase();
    let well_formed = mime.len() <= 100
        && mime.split('/').count() == 2
        && mime.split('/').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
        });
    if well_formed {
        Ok(mime)
    } else {
        Err(invalid("attachment MIME type is not valid"))
    }
}

/// Validate and decode one message's attachments, enforcing the count and total size limits
/// before any byte is written.
pub(crate) fn decode_attachments(
    inputs: &[AttachmentInput],
) -> CoreResult<Vec<(String, String, Vec<u8>)>> {
    if inputs.len() > MAX_ATTACHMENTS_PER_MESSAGE {
        return Err(invalid(format!(
            "at most {MAX_ATTACHMENTS_PER_MESSAGE} attachments per message"
        )));
    }
    let too_large = || {
        invalid(format!(
            "attachments exceed the {} MB limit",
            MAX_SEND_TOTAL_BYTES / (1024 * 1024)
        ))
    };
    let payloads: Vec<&str> = inputs
        .iter()
        .map(|input| {
            let data = input.data_base64.trim();
            // Tolerate a full data URL from `FileReader.readAsDataURL`.
            match data
                .strip_prefix("data:")
                .and_then(|rest| rest.split_once(','))
            {
                Some((_, payload)) => payload,
                None => data,
            }
        })
        .collect();
    // Reject on the encoded length first so an oversized payload is never decoded.
    let estimated: usize = payloads.iter().map(|p| p.len() / 4 * 3).sum();
    if estimated > MAX_SEND_TOTAL_BYTES + 3 * inputs.len() {
        return Err(too_large());
    }

    let mut total = 0usize;
    let mut out = Vec::with_capacity(inputs.len());
    for (input, payload) in inputs.iter().zip(payloads) {
        let name = sanitize_file_name(&input.name)?;
        let mime = normalize_mime(&input.mime)?;
        let bytes = BASE64
            .decode(payload)
            .map_err(|_| invalid("attachment data is not valid base64"))?;
        if bytes.is_empty() {
            return Err(invalid("attachment is empty"));
        }
        total += bytes.len();
        if total > MAX_SEND_TOTAL_BYTES {
            return Err(too_large());
        }
        out.push((name, mime, bytes));
    }
    Ok(out)
}

/// Write decoded attachments into `cache_dir` under unique names. On any failure the files
/// already written for this message are removed.
pub(crate) fn store_attachments(
    cache_dir: &Path,
    inputs: &[AttachmentInput],
) -> CoreResult<Vec<AttachmentView>> {
    let decoded = decode_attachments(inputs)?;
    if decoded.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(cache_dir)?;
    let mut stored: Vec<AttachmentView> = Vec::with_capacity(decoded.len());
    for (name, mime, bytes) in decoded {
        let path = cache_dir.join(format!("{}-{name}", Uuid::new_v4().simple()));
        if let Err(err) = write_private_file(&path, &bytes) {
            let _ = fs::remove_file(&path);
            for done in &stored {
                let _ = fs::remove_file(&done.path);
            }
            return Err(err.into());
        }
        stored.push(AttachmentView {
            path: path.to_string_lossy().into_owned(),
            mime: mime.clone(),
            name: Some(name),
            size: Some(bytes.len() as u64),
            url: if mime.starts_with("image/") && bytes.len() <= 8 * 1024 * 1024 {
                Some(format!("data:{mime};base64,{}", BASE64.encode(&bytes)))
            } else {
                None
            },
        });
    }
    Ok(stored)
}

fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.flush()
}

/// Identify an allowed image type from the file's leading bytes.
pub(crate) fn sniff_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Read an image from one of the readable app directories as `(mime, data_url)`.
///
/// The path is resolved (symlinks and `..` included) before the directory check, so nothing
/// outside the app's media directories can be read.
pub(crate) fn read_attachment_data_url(
    data_dir: &Path,
    path: &str,
) -> CoreResult<(String, String)> {
    let denied = || invalid("attachment path is outside the app media directories");
    let resolved = fs::canonicalize(Path::new(path)).map_err(|_| denied())?;
    let allowed = READABLE_DIRS.iter().any(|dir| {
        fs::canonicalize(data_dir.join(dir)).is_ok_and(|root| resolved.starts_with(&root))
    });
    if !allowed {
        return Err(denied());
    }
    let meta = fs::metadata(&resolved)?;
    if !meta.is_file() {
        return Err(denied());
    }
    if meta.len() > MAX_READ_BYTES {
        return Err(invalid(format!(
            "attachment exceeds the {} MB display limit",
            MAX_READ_BYTES / (1024 * 1024)
        )));
    }
    let bytes = fs::read(&resolved)?;
    let mime = sniff_image_mime(&bytes)
        .ok_or_else(|| invalid("attachment is not a supported image type"))?;
    let data_url = format!("data:{mime};base64,{}", BASE64.encode(&bytes));
    Ok((mime.to_string(), data_url))
}

impl HomiesEngine {
    /// The app data directory: the folder that holds the local index database.
    fn app_data_dir(&self) -> CoreResult<PathBuf> {
        let store = self.store.lock().expect("store lock");
        store
            .path()
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .ok_or_else(|| invalid("app data directory is not available"))
    }

    /// Write a message's attachments into the media cache without blocking the runtime.
    pub(crate) async fn store_outgoing_attachments(
        &self,
        inputs: &[AttachmentInput],
    ) -> CoreResult<Vec<AttachmentView>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let cache_dir = self.app_data_dir()?.join(MEDIA_CACHE_DIR);
        let inputs = inputs.to_vec();
        tokio::task::spawn_blocking(move || store_attachments(&cache_dir, &inputs))
            .await
            .map_err(|err| CoreError::Io(std::io::Error::other(err)))?
    }

    /// Read a cached image for display and answer with `CoreEvent::AttachmentRead`.
    pub(crate) async fn read_attachment(&self, path: &str) -> CoreResult<CoreEvent> {
        let data_dir = self.app_data_dir()?;
        let requested = path.to_string();
        let (mime, data_url) =
            tokio::task::spawn_blocking(move || read_attachment_data_url(&data_dir, &requested))
                .await
                .map_err(|err| CoreError::Io(std::io::Error::other(err)))??;
        Ok(CoreEvent::AttachmentRead {
            path: path.to_string(),
            mime,
            data_url,
        })
    }
}

#[cfg(test)]
#[path = "attachments_test.rs"]
mod tests;
