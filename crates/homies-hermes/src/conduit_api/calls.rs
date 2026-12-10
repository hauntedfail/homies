//! Outbound call signalling: rings, presence, outcomes, and the ring test.

use serde_json::{json, Value};

use crate::auth::GatewayHttpClient;
use crate::calls_api::{call_outcome_body, call_presence_body};
use crate::error::Result;

use super::BASE;

impl GatewayHttpClient {
    /// Calls that went out or settled after `after` (the `now` of the previous answer).
    pub async fn get_call_rings(&self, after: Option<f64>) -> Result<Value> {
        let after = after.map(|value| value.to_string());
        let query = after.as_deref().map(|value| ("after", value));
        self.get_json(&format!("{BASE}/calls/rings"), query.as_slice())
            .await
    }

    /// Mark the user as in a live call for `hold_s` more seconds; `0` releases it.
    pub async fn put_call_presence(&self, hold_s: u64) -> Result<Value> {
        self.put_json(
            &format!("{BASE}/calls/presence"),
            &[],
            &call_presence_body(hold_s),
        )
        .await
    }

    /// Report that the user declined or missed call `call_id`, `age_s` seconds ago.
    pub async fn post_call_outcome(
        &self,
        call_id: &str,
        session_ids: &[String],
        outcome: &str,
        title: &str,
        reason: &str,
        age_s: f64,
    ) -> Result<Value> {
        let body = call_outcome_body(call_id, session_ids, outcome, title, reason, age_s)?;
        self.post_json(&format!("{BASE}/calls/outcomes"), &[], &body)
            .await
    }

    /// Ring a test call on the paired devices.
    pub async fn post_call_test(&self) -> Result<Value> {
        self.post_json(&format!("{BASE}/calls/test"), &[], &json!({}))
            .await
    }
}
