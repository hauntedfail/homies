//! Per-session model and reasoning effort synchronization for 1:1 Hermes chats.

use homies_security::{unwrap_master_key, wrap_master_key};
use serde_json::Value;

use crate::engine::HomiesEngine;
use crate::error::{CoreError, CoreResult};

pub(crate) fn norm_opt(opt: Option<&str>) -> Option<String> {
    opt.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Persona fields of one `UpdateProfilePersona` command.
pub(crate) struct PersonaEdit {
    pub display_name: Option<String>,
    pub description: Option<String>,
    pub soul: Option<String>,
    pub title: Option<String>,
    pub avatar_data_url: Option<String>,
    pub clear_avatar: bool,
}

impl HomiesEngine {
    pub(crate) async fn update_profile_persona(
        &self,
        gateway_id: &str,
        profile: &str,
        edit: PersonaEdit,
    ) -> CoreResult<()> {
        let ws = self.clone_ws(gateway_id).await?;
        let edit_avatar = edit.clear_avatar || edit.avatar_data_url.is_some();
        if edit_avatar {
            ws.profiles_set_asset(profile, edit.avatar_data_url.as_deref(), edit.clear_avatar)
                .await?;
        }
        let has_profile_fields = edit.display_name.is_some()
            || edit.description.is_some()
            || edit.soul.is_some()
            || edit.title.is_some();
        if has_profile_fields || !edit_avatar {
            let configured = ws
                .profiles_configure(
                    profile,
                    edit.display_name.as_deref(),
                    edit.description.as_deref(),
                    edit.soul.as_deref(),
                    edit.title.as_deref(),
                )
                .await;
            if edit_avatar && configured.is_err() {
                // The gateway already applied the avatar even if it rejected the persona edit.
                self.sync_one_gateway(gateway_id).await?;
                self.emit_state().await;
            }
            configured?;
        }
        self.sync_one_gateway(gateway_id).await
    }

    pub(crate) async fn handle_set_passcode(&self, passcode: &str) -> CoreResult<()> {
        let wrap = wrap_master_key(&self.master_key, passcode)?;
        self.store
            .lock()
            .expect("store lock")
            .save_passcode_wrap(&wrap)?;
        *self.passcode_wrap.lock().expect("passcode lock") = Some(wrap);
        Ok(())
    }

    pub(crate) async fn handle_lock_app(&self) -> CoreResult<()> {
        self.state.write().await.locked = true;
        Ok(())
    }

    pub(crate) async fn handle_unlock_with_passcode(&self, passcode: &str) -> CoreResult<()> {
        let wrap_opt = self.passcode_wrap.lock().expect("passcode lock").clone();
        if let Some(wrap) = wrap_opt {
            let derived = unwrap_master_key(&wrap, passcode)?;
            if derived != self.master_key {
                return Err(CoreError::InvalidCommand("Incorrect passcode".to_string()));
            }
        }
        self.state.write().await.locked = false;
        Ok(())
    }
    pub(crate) async fn set_session_config(
        &self,
        conversation_id: &str,
        model: Option<&str>,
        provider: Option<&str>,
        reasoning_effort: Option<&str>,
    ) -> CoreResult<()> {
        if conversation_id.starts_with("room:") {
            return Err(CoreError::InvalidCommand(
                "Multi-gateway rooms use per-member gateway profiles rather than a single model override.".into(),
            ));
        }

        let target = self.direct_target(conversation_id).await?;
        let conversation_id = target.conversation_id.as_str();
        let profile = target.profile.clone();
        let ws = self.clone_ws(&target.gateway_id).await?;
        let target_sid = if let Some(rt) = target.runtime_session_id.clone() {
            rt
        } else {
            let snap = ws
                .session_resume(&target.session_id, profile.as_deref())
                .await?;
            let live = snap
                .get("session_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(&target.session_id)
                .to_string();
            if let Some(chat) = self
                .state
                .write()
                .await
                .direct_chats
                .get_mut(conversation_id)
            {
                chat.runtime_session_id = Some(live.clone());
                chat.needs_resubscribe = false;
            }
            live
        };

        let clean_model = norm_opt(model);
        let clean_provider = norm_opt(provider);
        if let Some(ref m) = clean_model {
            let wire_val = match clean_provider.as_deref() {
                Some(p) => format!("{p}:{m}"),
                None => m.clone(),
            };
            let _ = ws
                .config_set(Some(&target_sid), "model", &wire_val, profile.as_deref())
                .await?;
        }

        if let Some(raw_effort) = reasoning_effort {
            let trimmed = raw_effort.trim();
            if !trimmed.is_empty() {
                let _ = ws
                    .config_set(Some(&target_sid), "reasoning", trimmed, profile.as_deref())
                    .await?;
            }
        }

        {
            let mut st = self.state.write().await;
            if let Some(chat) = st.direct_chats.get_mut(conversation_id) {
                if let Some(m) = clean_model {
                    chat.model = Some(m);
                }
                if let Some(p) = clean_provider {
                    chat.provider = Some(p);
                }
                if let Some(r) = reasoning_effort {
                    let trimmed = r.trim();
                    chat.reasoning_effort = if trimmed.is_empty() || trimmed == "auto" {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                }
            }
        }
        self.emit_state().await;
        Ok(())
    }
}
