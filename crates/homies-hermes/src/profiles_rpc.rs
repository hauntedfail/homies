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
        self.call_rpc("profiles.configure", Some(params)).await
    }
}
