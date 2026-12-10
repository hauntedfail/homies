//! Request payloads for Conduit call presence and outcomes.

use serde_json::{json, Value};

use crate::error::{HermesError, Result};

pub(crate) fn call_presence_body(hold_s: u64) -> Value {
    json!({ "hold_s": hold_s })
}

pub(crate) fn call_outcome_body(
    call_id: &str,
    session_ids: &[String],
    outcome: &str,
    title: &str,
    reason: &str,
    age_s: f64,
) -> Result<Value> {
    if !matches!(outcome, "declined" | "missed") {
        return Err(HermesError::Protocol(format!(
            "call outcome must be declined or missed, got {outcome:?}"
        )));
    }
    if !age_s.is_finite() || age_s < 0.0 {
        return Err(HermesError::Protocol(format!(
            "call outcome age_s must be a non-negative number, got {age_s}"
        )));
    }
    Ok(json!({
        "call_id": call_id,
        "session_ids": session_ids,
        "outcome": outcome,
        "title": title,
        "reason": reason,
        "age_s": age_s,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_body_is_hold_seconds() {
        assert_eq!(call_presence_body(90), json!({ "hold_s": 90 }));
        assert_eq!(call_presence_body(0), json!({ "hold_s": 0 }));
    }

    #[test]
    fn outcome_body_has_every_key() {
        let ids = vec!["sess-1".to_string(), "sess-2".to_string()];
        let body = call_outcome_body("call-9", &ids, "declined", "Build", "busy", 2.5).unwrap();
        assert_eq!(
            body,
            json!({
                "call_id": "call-9",
                "session_ids": ["sess-1", "sess-2"],
                "outcome": "declined",
                "title": "Build",
                "reason": "busy",
                "age_s": 2.5,
            })
        );
        let missed = call_outcome_body("call-9", &[], "missed", "", "", 0.0).unwrap();
        assert_eq!(missed["outcome"], json!("missed"));
        assert_eq!(missed["session_ids"], json!([]));
        assert_eq!(missed["title"], json!(""));
    }

    #[test]
    fn outcome_body_rejects_other_outcomes_and_bad_ages() {
        let ids = vec!["sess-1".to_string()];
        for outcome in ["answered", "Declined", "", " missed"] {
            let err = call_outcome_body("call-9", &ids, outcome, "", "", 0.0).unwrap_err();
            assert!(matches!(err, HermesError::Protocol(_)), "{outcome:?}");
        }
        for age in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(call_outcome_body("call-9", &ids, "missed", "", "", age).is_err());
        }
    }
}
