//! HTTP socket-ticket minter for Hermes Agent WebSocket authentication.
//!
//! Uses `POST /api/webapp/socket-ticket?socket=gateway` with the
//! `X-Hermes-Session-Token` header, working around upstream
//! `NousResearch/hermes-agent#164024` where `hermes gateway attach --json`
//! mints tickets into a mismatched store.

use std::fmt;
use std::sync::Once;
use std::time::Duration;

use reqwest::header::ACCEPT;
use serde::{Deserialize, Serialize};

use crate::error::{HermesError, Result};
use crate::registry::AgentEndpoint;

/// Session authentication header required by the Hermes webapp ticket endpoint.
pub const SESSION_TOKEN_HEADER: &str = "X-Hermes-Session-Token";

const DEFAULT_HTTP_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_ERROR_BODY_BYTES: usize = 4096;

static RUSTLS_INIT: Once = Once::new();

/// Response payload returned by `POST /api/webapp/socket-ticket?socket=gateway`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketResponse {
    pub ticket: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<u64>,
}

impl fmt::Debug for TicketResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TicketResponse")
            .field("ticket", &"[REDACTED]")
            .field("expires_in", &self.expires_in)
            .finish()
    }
}

/// Idempotently install the `ring` crypto provider for `rustls` before any TLS call.
pub fn ensure_rustls_provider() {
    RUSTLS_INIT.call_once(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Construct a hardened `reqwest::Client` configured for Hermes ticket minting.
pub fn build_http_client() -> Result<reqwest::Client> {
    ensure_rustls_provider();
    reqwest::Client::builder()
        .timeout(DEFAULT_HTTP_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|err| HermesError::WebSocket(format!("failed to initialize HTTP client: {err}")))
}

/// Mint a single-use WebSocket ticket for the given Hermes endpoint.
///
/// Sends `POST <ticket_url>` with `X-Hermes-Session-Token: <session_token>` and
/// validates both HTTP 2xx status and a non-empty ticket string.
pub async fn mint_gateway_ticket(
    http: &reqwest::Client,
    endpoint: &AgentEndpoint,
    session_token: &str,
) -> Result<TicketResponse> {
    ensure_rustls_provider();

    let token = session_token.trim();
    if token.is_empty() {
        return Err(HermesError::Protocol(
            "session token must not be empty".to_string(),
        ));
    }

    let url = endpoint.ticket_url()?;
    let response = http
        .post(url)
        .header(SESSION_TOKEN_HEADER, token)
        .header(ACCEPT, "application/json")
        .send()
        .await
        .map_err(|err| {
            if err.is_timeout() {
                HermesError::Timeout
            } else {
                HermesError::WebSocket(format!("ticket mint request failed: {err}"))
            }
        })?;

    let status = response.status();
    let body_bytes = response.bytes().await.map_err(|err| {
        HermesError::Protocol(format!("failed to read ticket response body: {err}"))
    })?;

    if !status.is_success() {
        let truncated = if body_bytes.len() > MAX_ERROR_BODY_BYTES {
            &body_bytes[..MAX_ERROR_BODY_BYTES]
        } else {
            &body_bytes[..]
        };
        let body = String::from_utf8_lossy(truncated).into_owned();
        return Err(HermesError::TicketMintFailed {
            status: status.as_u16(),
            body,
        });
    }

    let parsed: TicketResponse = serde_json::from_slice(&body_bytes).map_err(|err| {
        HermesError::Protocol(format!("invalid ticket response JSON: {err}"))
    })?;

    let ticket = parsed.ticket.trim().to_string();
    if ticket.is_empty() {
        return Err(HermesError::Protocol(
            "ticket response contained an empty ticket".to_string(),
        ));
    }

    Ok(TicketResponse {
        ticket,
        expires_in: parsed.expires_in,
    })
}
