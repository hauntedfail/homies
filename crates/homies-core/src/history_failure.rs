//! Classification of a persisted failed-turn row into a structured failure view.

use serde_json::Value;

use crate::dto_views::TurnFailureView;

pub(crate) fn is_failed_turn_row(row: &Value) -> bool {
    let matches = |key: &str, vals: &[&str]| {
        row.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .is_some_and(|v| vals.iter().any(|expected| v.eq_ignore_ascii_case(expected)))
    };
    matches("display_kind", &["failed_turn"])
        || matches("event_kind", &["turn.failed", "failed_turn"])
}

pub(crate) fn parse_turn_failure(row: &Value, text: &str, prior_tools: u32) -> TurnFailureView {
    // The gateway persists this on the transcript row as `display_metadata`; older rows and
    // alternate writers use a flat `metadata` object, so all three shapes are honoured.
    let meta = |key: &str| {
        row.get(key)
            .or_else(|| row.get("display_metadata").and_then(|m| m.get(key)))
            .or_else(|| row.get("metadata").and_then(|m| m.get(key)))
    };
    let meta_str = |key: &str| {
        meta(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let lower = text.trim().to_ascii_lowercase();
    let generic = lower.contains("your request was not processed")
        || (lower.contains("was not processed") && lower.contains("send it again"))
        || lower.contains("partially processed");
    let failure_reason = ["failure_reason", "error", "reason", "detail"]
        .iter()
        .find_map(|k| meta_str(k))
        .or_else(|| (!text.trim().is_empty() && !generic).then(|| text.trim().to_string()));
    let failure_code = meta_str("failure_code");
    let failure_retryable = ["failure_retryable", "retryable"]
        .iter()
        .find_map(|k| meta(k).and_then(Value::as_bool));
    let explicit_tools = ["tool_count", "tool_call_count"]
        .iter()
        .find_map(|k| meta(k).and_then(Value::as_u64))
        .and_then(|n| u32::try_from(n).ok());
    let inline_tools = row
        .get("tool_events")
        .and_then(Value::as_array)
        .map(|a| a.len() as u32)
        .filter(|n| *n > 0);
    let tool_count = explicit_tools
        .or(inline_tools)
        .or_else(|| (prior_tools > 0).then_some(prior_tools));
    let looks_partial = [
        "partially",
        "after running tools",
        "ran tools",
        "tools already ran",
        "tool call",
        "partial_side_effects",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
    let partial = ["partial", "partial_side_effects"]
        .iter()
        .find_map(|k| meta(k).and_then(Value::as_bool))
        .unwrap_or_else(|| tool_count.unwrap_or(0) > 0 || looks_partial);
    TurnFailureView {
        failure_reason,
        failure_code,
        failure_retryable,
        partial,
        tool_count,
    }
}
