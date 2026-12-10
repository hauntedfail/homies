//! Profile persona and avatar JSON-RPC methods.

use serde_json::{json, Value};

use crate::client::GatewayConnection;
use crate::error::{HermesError, Result};

impl GatewayConnection {
    pub async fn profiles_get_asset(&self, profile: &str, asset: &str) -> Result<Value> {
        self.call_rpc(
            "profiles.get_asset",
            Some(json!({"name": profile, "asset": asset})),
        )
        .await
    }

    pub async fn profiles_set_asset(
        &self,
        profile: &str,
        data: Option<&str>,
        clear: bool,
    ) -> Result<Value> {
        let params = match (data, clear) {
            (None, true) => json!({"name": profile, "asset": "avatar", "clear": true}),
            (Some(data), false) if !data.is_empty() => {
                json!({"name": profile, "asset": "avatar", "data": data})
            }
            _ => {
                return Err(HermesError::Protocol(
                    "expected either avatar data or clear=true".into(),
                ))
            }
        };
        self.call_rpc("profiles.set_asset", Some(params)).await
    }

    pub async fn profiles_describe(&self, profile: &str) -> Result<Value> {
        self.call_rpc("profiles.describe", Some(json!({"name": profile})))
            .await
    }

    pub async fn profiles_configure(
        &self,
        profile: &str,
        display_name: Option<&str>,
        description: Option<&str>,
        soul: Option<&str>,
        title: Option<&str>,
    ) -> Result<Value> {
        let mut params = json!({"name": profile});
        for (key, value) in [
            ("display_name", display_name),
            ("description", description),
            ("soul", soul),
        ] {
            if let Some(value) = value {
                params[key] = value.into();
            }
        }
        if let Some(title) = title {
            params["ui_meta"] = json!({"hermes-bots": {"title": title}});
        }
        let response = self.call_rpc("profiles.configure", Some(params)).await?;
        for (field, requested) in [
            ("soul", soul.is_some()),
            ("description", description.is_some()),
        ] {
            if requested {
                require_applied(&response, field)?;
            }
        }
        Ok(response)
    }
}

/// The RPC can succeed even when a requested section failed to reach disk.
fn require_applied(response: &Value, field: &str) -> Result<()> {
    if response["applied"][field].as_bool() == Some(true) {
        return Ok(());
    }
    Err(HermesError::Protocol(format!(
        "Gateway did not confirm the {field} update"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configure_requires_an_acknowledgement_for_the_submitted_field() {
        assert!(require_applied(&json!({"ok": true, "applied": {"soul": true}}), "soul").is_ok());
        assert!(
            require_applied(&json!({"ok": false, "applied": {"soul": false}}), "soul").is_err()
        );
        assert!(require_applied(
            &json!({"ok": true, "applied": {"soul": true}}),
            "description"
        )
        .is_err());
    }
}
