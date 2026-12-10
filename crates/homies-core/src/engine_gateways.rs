//! Gateway registration, KeyStore credential management, WS lifecycle, and Link setup.

use std::sync::Arc;

use homies_hermes::{
    parse_conduit_connect_uri, AgentEndpoint, GatewayAuthMode, GatewayCredentials,
    GatewayHttpClient,
};

use crate::engine::{
    gateway_cf_secret_account, gateway_secret_account, ConnectedGateway, HomiesEngine,
};
use crate::error::{CoreError, CoreResult};
use crate::group_orchestrator::ensure_linked_pair;
use crate::state::GatewayRuntimeState;

impl HomiesEngine {
    pub(crate) async fn register_gateway(
        self: &Arc<Self>,
        endpoint: AgentEndpoint,
        secret: &str,
        cf_access_client_secret: Option<&str>,
    ) -> CoreResult<()> {
        endpoint.validate()?;
        let id = endpoint.id.clone();

        if !secret.is_empty() {
            self.keystore
                .set_secret(&gateway_secret_account(&id), secret)?;
        }
        if let Some(cf_sec) = cf_access_client_secret
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.keystore
                .set_secret(&gateway_cf_secret_account(&id), cf_sec)?;
        }

        self.store
            .lock()
            .expect("store lock")
            .save_agent_endpoint(&endpoint)?;
        self.fleet
            .lock()
            .expect("fleet lock")
            .upsert(endpoint.clone())?;

        {
            let mut st = self.state.write().await;
            st.gateways
                .entry(id.clone())
                .or_insert_with(|| GatewayRuntimeState {
                    endpoint_id: id.clone(),
                    ..Default::default()
                });
        }

        if endpoint.enabled {
            let _ = self.connect_gateway(&id).await;
        }
        Ok(())
    }

    pub(crate) async fn import_conduit_uri(
        self: &Arc<Self>,
        uri: &str,
        gateway_id: Option<&str>,
        display_name: Option<&str>,
    ) -> CoreResult<()> {
        let parsed = parse_conduit_connect_uri(uri)?;
        let host = parsed
            .base_http_url
            .split("://")
            .nth(1)
            .unwrap_or("gateway")
            .split('/')
            .next()
            .unwrap_or("gateway")
            .split(':')
            .next()
            .unwrap_or("gateway");
        let id = gateway_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                host.split('.')
                    .next()
                    .unwrap_or("gateway")
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || c == '-' {
                            c
                        } else {
                            '-'
                        }
                    })
                    .collect()
            });
        let label = display_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| id.clone());

        let mut ep = AgentEndpoint::new(id, label, parsed.base_http_url);
        if let Some(u) = parsed.username {
            ep = ep
                .with_auth_mode(GatewayAuthMode::Password)
                .with_username(u);
        }
        let secret = parsed.password.unwrap_or_default();
        self.register_gateway(ep, &secret, None).await
    }

    pub(crate) async fn update_gateway_secret(
        self: &Arc<Self>,
        gateway_id: &str,
        secret: &str,
        cf_access_client_secret: Option<&str>,
    ) -> CoreResult<()> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidCommand(
                "password or token cannot be empty".to_string(),
            ));
        }
        let mut endpoint = self
            .fleet
            .lock()
            .expect("fleet lock")
            .find(gateway_id)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(format!("gateway '{gateway_id}' not found")))?;

        self.keystore
            .set_secret(&gateway_secret_account(gateway_id), trimmed)?;
        if let Some(cf_sec) = cf_access_client_secret
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            self.keystore
                .set_secret(&gateway_cf_secret_account(gateway_id), cf_sec)?;
        }

        endpoint.enabled = true;
        self.store
            .lock()
            .expect("store lock")
            .save_agent_endpoint(&endpoint)?;
        self.fleet.lock().expect("fleet lock").upsert(endpoint)?;

        {
            let mut st = self.state.write().await;
            if let Some(gw) = st.gateways.get_mut(gateway_id) {
                gw.last_error = None;
            }
        }
        self.connect_gateway(gateway_id).await
    }

    pub(crate) async fn remove_gateway(&self, gateway_id: &str) -> CoreResult<()> {
        let _ = self.disconnect_gateway(gateway_id).await;
        self.fleet.lock().expect("fleet lock").remove(gateway_id);
        self.store
            .lock()
            .expect("store lock")
            .delete_agent_endpoint(gateway_id)?;
        let _ = self
            .keystore
            .delete_secret(&gateway_secret_account(gateway_id));
        let _ = self
            .keystore
            .delete_secret(&gateway_cf_secret_account(gateway_id));

        let mut st = self.state.write().await;
        st.release_gateway_chats(gateway_id);
        st.gateways.remove(gateway_id);
        let fleet = self.fleet.lock().expect("fleet lock").clone();
        st.recompute_unified_rooms(&fleet);
        Ok(())
    }

    pub(crate) async fn connect_gateway(self: &Arc<Self>, gateway_id: &str) -> CoreResult<()> {
        let endpoint = self
            .fleet
            .lock()
            .expect("fleet lock")
            .find(gateway_id)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(format!("gateway '{gateway_id}' not found")))?;

        {
            let mut st = self.state.write().await;
            let entry = st.gateways.entry(gateway_id.to_string()).or_default();
            entry.endpoint_id = gateway_id.to_string();
            entry.connecting = true;
            entry.last_error = None;
        }
        self.emit_state().await;

        let secret = self
            .keystore
            .get_secret(&gateway_secret_account(gateway_id))?
            .map(|z| z.to_string())
            .unwrap_or_default();
        let cf_secret = self
            .keystore
            .get_secret(&gateway_cf_secret_account(gateway_id))?
            .map(|z| z.to_string());

        let creds = GatewayCredentials {
            username: endpoint.username.clone(),
            secret,
            cf_access_client_id: endpoint.cf_access_client_id.clone(),
            cf_access_client_secret: cf_secret,
            extra_headers: endpoint.extra_headers.clone(),
        };

        let mut http = match GatewayHttpClient::new(endpoint.clone(), creds) {
            Ok(h) => h,
            Err(err) => {
                self.record_gateway_error(gateway_id, &err.to_string())
                    .await;
                return Err(CoreError::Hermes(err));
            }
        };

        let (ws_auth, info) = match http.authenticate_and_mint_ws_auth().await {
            Ok(res) => res,
            Err(err) => {
                self.record_gateway_error(gateway_id, &err.to_string())
                    .await;
                return Err(CoreError::Hermes(err));
            }
        };

        let ws = match self.gateway_client.connect_with_http(&http, &ws_auth).await {
            Ok(c) => c,
            Err(err) => {
                self.record_gateway_error(gateway_id, &err.to_string())
                    .await;
                return Err(CoreError::Hermes(err));
            }
        };

        // Best-effort owner identity; gateways that predate `runtime.describe` answer an error.
        let described = ws.runtime_describe().await.ok();
        let session_authority = ws.is_session_authority();

        let mut rx = ws.subscribe();
        let eng = Arc::clone(self);
        let gid = gateway_id.to_string();
        let ws_task = tokio::spawn(async move {
            while let Ok(ev) = rx.recv().await {
                eng.handle_ws_event(&gid, ev).await;
            }
            eng.mark_gateway_disconnected(&gid).await;
        });

        {
            let mut conns = self.connections.lock().await;
            conns.insert(
                gateway_id.to_string(),
                ConnectedGateway {
                    http,
                    ws,
                    ws_task,
                    sync_lock: Default::default(),
                    display_name: endpoint.display_name.clone(),
                },
            );
        }

        {
            let mut st = self.state.write().await;
            let entry = st.gateways.entry(gateway_id.to_string()).or_default();
            entry.connected = true;
            entry.connecting = false;
            entry.server_version = info.server_version;
            entry.authenticated_user = info.user_id.or(info.display_name);
            entry.last_error = None;
            entry.session_authority = session_authority;
            entry.loopback = is_loopback_url(&endpoint.base_http_url);
            if let Some(desc) = &described {
                entry.apply_runtime_description(desc);
            }
        }
        self.remember_gateway_identity(gateway_id).await;

        let _ = self.sync_one_gateway(gateway_id).await;
        Ok(())
    }

    pub(crate) async fn disconnect_gateway(&self, gateway_id: &str) -> CoreResult<()> {
        let removed = self.connections.lock().await.remove(gateway_id);
        if let Some(conn) = removed {
            conn.ws_task.abort();
            let _ = conn.ws.close().await;
        }
        self.mark_gateway_disconnected(gateway_id).await;
        Ok(())
    }

    async fn record_gateway_error(&self, gateway_id: &str, message: &str) {
        let mut st = self.state.write().await;
        let entry = st.gateways.entry(gateway_id.to_string()).or_default();
        entry.connected = false;
        entry.connecting = false;
        entry.last_error = Some(message.to_string());
    }

    pub(crate) async fn mark_gateway_disconnected(&self, gateway_id: &str) {
        let mut st = self.state.write().await;
        if let Some(entry) = st.gateways.get_mut(gateway_id) {
            entry.connected = false;
            entry.connecting = false;
        }
    }

    pub(crate) async fn setup_gateway_multiplayer(
        &self,
        gateway_id: &str,
        profile: Option<&str>,
        interrupt: bool,
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let setup = http.post_rooms_setup(profile, interrupt).await?;
        let mut st = self.state.write().await;
        if let Some(gw) = st.gateways.get_mut(gateway_id) {
            gw.rooms_setup_ready = setup.ready;
        }
        Ok(())
    }

    pub(crate) async fn link_gateways(
        &self,
        host_gateway_id: &str,
        target_gateway_id: &str,
        mark_own: bool,
    ) -> CoreResult<()> {
        let (http_a, label_a) = self.clone_http_and_label(host_gateway_id).await?;
        let (http_b, label_b) = self.clone_http_and_label(target_gateway_id).await?;
        let _ = ensure_linked_pair(&http_a, &label_a, &http_b, &label_b, mark_own).await?;
        let _ = self.sync_one_gateway(host_gateway_id).await;
        let _ = self.sync_one_gateway(target_gateway_id).await;
        Ok(())
    }

    pub(crate) async fn set_gateway_link_own(
        &self,
        gateway_id: &str,
        link_id: &str,
        own: bool,
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let _ = http.set_link_own(link_id, own).await?;
        let _ = self.sync_one_gateway(gateway_id).await;
        Ok(())
    }

    pub(crate) async fn unlink_gateway(&self, gateway_id: &str, link_id: &str) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let _ = http.delete_link(link_id).await?;
        let _ = self.sync_one_gateway(gateway_id).await;
        Ok(())
    }

    pub(crate) async fn clone_http(&self, gateway_id: &str) -> CoreResult<GatewayHttpClient> {
        let guard = self.connections.lock().await;
        guard
            .get(gateway_id)
            .map(|c| c.http.clone())
            .ok_or_else(|| CoreError::NotFound(format!("gateway '{gateway_id}' is not connected")))
    }

    pub(crate) async fn clone_http_and_label(
        &self,
        gateway_id: &str,
    ) -> CoreResult<(GatewayHttpClient, String)> {
        let guard = self.connections.lock().await;
        guard
            .get(gateway_id)
            .map(|c| (c.http.clone(), c.display_name.clone()))
            .ok_or_else(|| CoreError::NotFound(format!("gateway '{gateway_id}' is not connected")))
    }

    pub(crate) async fn clone_ws(
        &self,
        gateway_id: &str,
    ) -> CoreResult<homies_hermes::GatewayConnection> {
        let guard = self.connections.lock().await;
        guard
            .get(gateway_id)
            .map(|c| c.ws.clone())
            .ok_or_else(|| CoreError::NotFound(format!("gateway '{gateway_id}' is not connected")))
    }
}

/// True when the endpoint URL points at this machine.
fn is_loopback_url(base_http_url: &str) -> bool {
    let rest = base_http_url
        .split_once("://")
        .map_or(base_http_url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host_port.split(':').next().unwrap_or_default(),
    };
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::is_loopback_url;

    #[test]
    fn loopback_urls_are_recognized() {
        for url in [
            "http://127.0.0.1:9119",
            "http://localhost:9119/base",
            "http://[::1]:9119",
            "https://user@LOCALHOST",
        ] {
            assert!(is_loopback_url(url), "{url}");
        }
        for url in [
            "https://yumeko.haunted.fail",
            "http://192.168.1.20:9119",
            "http://localhost.evil.example",
        ] {
            assert!(!is_loopback_url(url), "{url}");
        }
    }
}
