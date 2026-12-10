//! Conduit HTTP helpers for `/memory/context` and `/personality`, plus
//! deterministic parsing of Hermes builtin memory context blocks.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::auth::GatewayHttpClient;
use crate::error::Result;

use super::{profile_query, query_refs, BASE};

const FRAME_RULE_CHAR: char = '═';
const FRAME_RULE_LEN: usize = 46;
const MEMORY_BLOCK_PREFIX: &str = "MEMORY (your personal notes)";
const USER_PROFILE_BLOCK_PREFIX: &str = "USER PROFILE (who the user is)";

/// Response returned by `GET /api/plugins/conduit_push/memory/context?profile=NAME`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryContextResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub recall: Option<Value>,
}

/// Response returned by `GET /api/plugins/conduit_push/personality?profile=NAME`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PersonalityResponse {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub text: Option<String>,
}

/// Builtin read-only snapshots extracted from Conduit `/memory/context` rendered text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedMemoryContext {
    pub memory: Option<String>,
    pub user_profile: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameBlockKind {
    Memory,
    UserProfile,
    Other,
}

fn is_frame_rule(line: &str) -> bool {
    let mut count = 0usize;
    for ch in line.chars() {
        if ch != FRAME_RULE_CHAR {
            return false;
        }
        count += 1;
    }
    count == FRAME_RULE_LEN
}

fn classify_frame_title(title: &str) -> FrameBlockKind {
    let trimmed = title.trim();
    if matches_block_prefix(trimmed, MEMORY_BLOCK_PREFIX) {
        FrameBlockKind::Memory
    } else if matches_block_prefix(trimmed, USER_PROFILE_BLOCK_PREFIX) {
        FrameBlockKind::UserProfile
    } else {
        FrameBlockKind::Other
    }
}

fn matches_block_prefix(title: &str, prefix: &str) -> bool {
    let Some(rest) = title.strip_prefix(prefix) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('[') || rest.starts_with(char::is_whitespace)
}

/// Parses builtin `MEMORY (your personal notes)` and `USER PROFILE (who the user is)`
/// framed blocks from Conduit `/memory/context` text while ignoring external provider preambles
/// and any unrecognized framed sections.
pub fn parse_memory_context_blocks(rendered: &str) -> ParsedMemoryContext {
    let lines: Vec<&str> = rendered
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();

    let mut frame_starts: Vec<(usize, FrameBlockKind)> = Vec::new();
    let mut idx = 0usize;
    while idx + 2 < lines.len() {
        if is_frame_rule(lines[idx]) && is_frame_rule(lines[idx + 2]) {
            let kind = classify_frame_title(lines[idx + 1]);
            frame_starts.push((idx, kind));
            idx += 3;
            continue;
        }
        idx += 1;
    }

    let mut parsed = ParsedMemoryContext::default();
    for (pos, &(start_idx, kind)) in frame_starts.iter().enumerate() {
        let body_start = start_idx + 3;
        let body_end = frame_starts
            .get(pos + 1)
            .map(|&(next_start, _)| next_start)
            .unwrap_or(lines.len());

        let mut slice = if body_start <= body_end {
            &lines[body_start..body_end]
        } else {
            &[]
        };
        while slice.last().is_some_and(|line| line.is_empty()) {
            slice = &slice[..slice.len() - 1];
        }
        let body = slice.join("\n");

        match kind {
            FrameBlockKind::Memory if parsed.memory.is_none() => {
                parsed.memory = Some(body);
            }
            FrameBlockKind::UserProfile if parsed.user_profile.is_none() => {
                parsed.user_profile = Some(body);
            }
            _ => {}
        }
    }

    parsed
}

impl GatewayHttpClient {
    /// Fetch rendered memory context for a profile from Conduit (`/memory/context`).
    pub async fn get_memory_context(&self, profile: Option<&str>) -> Result<MemoryContextResponse> {
        let query = profile_query("profile", profile);
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/memory/context"), &refs)
            .await
    }

    /// Fetch read-only personality text for a profile from Conduit (`/personality`).
    pub async fn get_personality(&self, profile: Option<&str>) -> Result<PersonalityResponse> {
        let query = profile_query("profile", profile);
        let refs = query_refs(&query);
        self.get_json(&format!("{BASE}/personality"), &refs).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> String {
        "═".repeat(46)
    }

    #[test]
    fn parses_builtin_memory_and_user_profile_and_ignores_external_preamble() {
        let r = rule();
        let raw = format!(
            "External provider preamble (Honcho)\nSome recalled facts here.\n\n\
             {r}\nMEMORY (your personal notes) [42% - 924/2,200 chars]\n{r}\n\
             - Keep Rust files under 450 lines.\n- Verify before commit.\n\n\
             {r}\nUSER PROFILE (who the user is) [18% - 240/1,375 chars]\n{r}\n\
             - macOS arm64 workstation.\n"
        );
        let parsed = parse_memory_context_blocks(&raw);
        assert_eq!(
            parsed.memory.as_deref(),
            Some("- Keep Rust files under 450 lines.\n- Verify before commit.")
        );
        assert_eq!(
            parsed.user_profile.as_deref(),
            Some("- macOS arm64 workstation.")
        );
    }

    #[test]
    fn ignores_external_provider_only_context() {
        let raw = "External provider summary:\nNo builtin frames present.";
        let parsed = parse_memory_context_blocks(raw);
        assert_eq!(parsed.memory, None);
        assert_eq!(parsed.user_profile, None);
    }

    #[test]
    fn terminates_builtin_block_at_next_unrecognized_frame_and_preserves_short_rules() {
        let r = rule();
        let raw = format!(
            "{r}\nMEMORY (your personal notes) [10%]\n{r}\n\
             Line one\n══════════\nLine two\n\n\
             {r}\nEXTERNAL RECALL [3 items]\n{r}\n\
             Must not bleed into memory.\n\n\
             {r}\nUSER PROFILE (who the user is) [5%]\n{r}\r\n\
             User note\r\n"
        );
        let parsed = parse_memory_context_blocks(&raw);
        assert_eq!(
            parsed.memory.as_deref(),
            Some("Line one\n══════════\nLine two")
        );
        assert_eq!(parsed.user_profile.as_deref(), Some("User note"));
    }

    #[test]
    fn preserves_empty_identifiable_block_as_some_empty_string() {
        let r = rule();
        let raw = format!("{r}\nMEMORY (your personal notes) [0%]\n{r}\n");
        let parsed = parse_memory_context_blocks(&raw);
        assert_eq!(parsed.memory.as_deref(), Some(""));
        assert_eq!(parsed.user_profile, None);
    }
}
