//! Identity file read/write orchestration for the Muse-style Identity inspector.
//!
//! Maps each identity slot to the actual Hermes RPC or Conduit HTTP endpoint:
//! - `SOUL.md`: `profiles.describe` / `profiles.configure` WS RPC, with read-only
//!   fallback to `GET /api/plugins/conduit_push/personality?profile=NAME`.
//! - `MEMORY.md` and `USER.md`: read-only snapshots parsed from builtin 46-rule
//!   blocks in `GET /api/plugins/conduit_push/memory/context?profile=NAME`.
//! - `IDENTITY.md`: explicitly unavailable on the current backend.

use homies_hermes::parse_memory_context_blocks;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};

/// Supported identity document slots shown in the Identity tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IdentityFileKind {
    #[serde(rename = "SOUL.md")]
    Soul,
    #[serde(rename = "IDENTITY.md")]
    Identity,
    #[serde(rename = "MEMORY.md")]
    Memory,
    #[serde(rename = "USER.md")]
    User,
}

impl IdentityFileKind {
    pub fn as_filename(self) -> &'static str {
        match self {
            Self::Soul => "SOUL.md",
            Self::Identity => "IDENTITY.md",
            Self::Memory => "MEMORY.md",
            Self::User => "USER.md",
        }
    }
}

/// Capability-aware read result for a single identity document slot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityFileReadResult {
    pub available: bool,
    pub writable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl IdentityFileReadResult {
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            available: false,
            writable: false,
            content: None,
            updated_at: None,
            reason: Some(reason.into()),
        }
    }
}

/// Confirmed write result for an editable identity file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityFileWriteResult {
    pub ok: bool,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

impl HomiesEngine {
    /// Read one identity document slot using only real active gateway/profile identifiers.
    pub async fn read_identity_file(
        &self,
        gateway_id: &str,
        profile: &str,
        file: IdentityFileKind,
    ) -> CoreResult<IdentityFileReadResult> {
        if self.state.read().await.locked {
            return Err(CoreError::Locked(
                "Homies is locked; unlock with passcode first".to_string(),
            ));
        }

        let gateway_id = gateway_id.trim();
        let profile = profile.trim();
        if gateway_id.is_empty() || profile.is_empty() {
            return Err(CoreError::InvalidCommand(
                "gateway_id and profile must not be empty".to_string(),
            ));
        }

        match file {
            IdentityFileKind::Identity => Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            )),
            IdentityFileKind::Soul => self.read_soul_file(gateway_id, profile).await,
            IdentityFileKind::Memory | IdentityFileKind::User => {
                self.read_memory_snapshot(gateway_id, profile, file).await
            }
        }
    }

    /// Write an editable identity document slot (`SOUL.md` via `profiles.configure`).
    pub async fn write_identity_file(
        &self,
        gateway_id: &str,
        profile: &str,
        file: IdentityFileKind,
        content: &str,
    ) -> CoreResult<IdentityFileWriteResult> {
        if self.state.read().await.locked {
            return Err(CoreError::Locked(
                "Homies is locked; unlock with passcode first".to_string(),
            ));
        }

        let gateway_id = gateway_id.trim();
        let profile = profile.trim();
        if gateway_id.is_empty() || profile.is_empty() {
            return Err(CoreError::InvalidCommand(
                "gateway_id and profile must not be empty".to_string(),
            ));
        }

        match file {
            IdentityFileKind::Soul => {
                let ws = self.clone_ws(gateway_id).await?;
                let resp = ws
                    .profiles_configure(profile, None, None, Some(content), None)
                    .await?;
                let profile_obj = resp
                    .get("profile")
                    .filter(|v| v.is_object())
                    .unwrap_or(&resp);
                let updated_at = extract_file_specific_timestamp(
                    &resp,
                    profile_obj,
                    "SOUL.md",
                    &["soul_updated_at", "soul_mtime", "soul_modified_at"],
                );
                let _ = self.sync_one_gateway(gateway_id).await;
                self.emit_state().await;
                Ok(IdentityFileWriteResult {
                    ok: true,
                    content: content.to_string(),
                    updated_at,
                })
            }
            IdentityFileKind::Identity => Err(CoreError::InvalidCommand(
                "IDENTITY.md is not available on this gateway".to_string(),
            )),
            IdentityFileKind::Memory | IdentityFileKind::User => Err(CoreError::InvalidCommand(
                format!("{} is read-only on this gateway", file.as_filename()),
            )),
        }
    }

    async fn read_soul_file(
        &self,
        gateway_id: &str,
        profile: &str,
    ) -> CoreResult<IdentityFileReadResult> {
        if let Ok(ws) = self.clone_ws(gateway_id).await {
            if let Ok(val) = ws.profiles_describe(profile).await {
                let profile_obj = val.get("profile").filter(|v| v.is_object()).unwrap_or(&val);
                let recognized = profile_obj.get("soul").is_some()
                    || profile_obj.get("name").is_some()
                    || val.get("ok").and_then(Value::as_bool) == Some(true);
                if recognized {
                    let content = profile_obj
                        .get("soul")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let updated_at = extract_file_specific_timestamp(
                        &val,
                        profile_obj,
                        "SOUL.md",
                        &["soul_updated_at", "soul_mtime", "soul_modified_at"],
                    );
                    return Ok(IdentityFileReadResult {
                        available: true,
                        writable: true,
                        content: Some(content),
                        updated_at,
                        reason: None,
                    });
                }
            }
        }

        if let Ok(http) = self.clone_http(gateway_id).await {
            if let Ok(resp) = http.get_personality(Some(profile)).await {
                if let Some(text) = resp.text.filter(|_| resp.ok && resp.available) {
                    return Ok(IdentityFileReadResult {
                        available: true,
                        writable: false,
                        content: Some(text),
                        updated_at: None,
                        reason: Some("Read-only snapshot via /personality".to_string()),
                    });
                }
            }
        }

        Ok(IdentityFileReadResult::unavailable(
            "Not available on this gateway",
        ))
    }

    async fn read_memory_snapshot(
        &self,
        gateway_id: &str,
        profile: &str,
        file: IdentityFileKind,
    ) -> CoreResult<IdentityFileReadResult> {
        let Ok(http) = self.clone_http(gateway_id).await else {
            return Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            ));
        };

        let Ok(resp) = http.get_memory_context(Some(profile)).await else {
            return Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            ));
        };

        if !resp.ok || !resp.available {
            return Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            ));
        }

        let Some(context) = resp.context.as_deref() else {
            return Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            ));
        };

        let parsed = parse_memory_context_blocks(context);
        let content = match file {
            IdentityFileKind::Memory => parsed.memory,
            IdentityFileKind::User => parsed.user_profile,
            _ => None,
        };

        match content {
            Some(text) => Ok(IdentityFileReadResult {
                available: true,
                writable: false,
                content: Some(text),
                updated_at: None,
                reason: None,
            }),
            None => Ok(IdentityFileReadResult::unavailable(
                "Not available on this gateway",
            )),
        }
    }
}

/// Extracts a revision timestamp strictly from a file-specific server field.
/// Generic profile timestamps (such as top-level `updated_at`) are ignored.
pub(crate) fn extract_file_specific_timestamp(
    root: &Value,
    profile_obj: &Value,
    filename: &str,
    keys: &[&str],
) -> Option<String> {
    for container in [profile_obj, root] {
        for key in keys {
            if let Some(ts) = container.get(*key).and_then(parse_server_timestamp) {
                return Some(ts);
            }
        }
        if let Some(file_meta) = container.get("files").and_then(|files| files.get(filename)) {
            for meta_key in ["updated_at", "mtime", "modified_at"] {
                if let Some(ts) = file_meta.get(meta_key).and_then(parse_server_timestamp) {
                    return Some(ts);
                }
            }
        }
    }
    None
}

fn parse_server_timestamp(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        Value::Number(epoch) => Some(epoch.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn ignores_generic_profile_updated_at_and_reads_file_specific_fields() {
        let generic = json!({
            "name": "default",
            "soul": "Be concise.",
            "updated_at": "2026-10-12T00:00:00Z"
        });
        assert_eq!(
            extract_file_specific_timestamp(
                &generic,
                &generic,
                "SOUL.md",
                &["soul_updated_at", "soul_mtime", "soul_modified_at"],
            ),
            None
        );

        let specific = json!({
            "profile": {
                "name": "default",
                "soul": "Be concise.",
                "soul_updated_at": "2026-10-12T09:30:00Z"
            }
        });
        assert_eq!(
            extract_file_specific_timestamp(
                &specific,
                &specific["profile"],
                "SOUL.md",
                &["soul_updated_at", "soul_mtime", "soul_modified_at"],
            )
            .as_deref(),
            Some("2026-10-12T09:30:00Z")
        );

        let nested = json!({
            "files": {
                "SOUL.md": {
                    "mtime": 1791763200
                }
            }
        });
        assert_eq!(
            extract_file_specific_timestamp(
                &nested,
                &nested,
                "SOUL.md",
                &["soul_updated_at", "soul_mtime", "soul_modified_at"],
            )
            .as_deref(),
            Some("1791763200")
        );
    }
}
