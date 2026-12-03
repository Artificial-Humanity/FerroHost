//! Codex transcript paths and rollout route metadata.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Environment marker naming the Codex sandbox.
pub const SANDBOX_ENV: &str = "CODEX_SANDBOX";

/// Thread ID exported by the Codex harness.
pub const THREAD_ID_ENV: &str = "CODEX_THREAD_ID";

/// Maximum number of rollout head lines considered for route metadata.
pub const ROLLOUT_METADATA_MAX_LINES: usize = 20;

/// Decode a thread ID and working directory from a caller-provided rollout head.
/// The path supplies only a filename fallback. A subagent marker encountered
/// before both fields are found returns an empty ID and no working directory.
pub fn rollout_route_metadata(path: &Path, head: &str) -> (String, Option<PathBuf>) {
    let mut thread_id = String::new();
    let mut cwd = None;
    for line in head.lines().take(ROLLOUT_METADATA_MAX_LINES) {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if rollout_is_subagent(&row) {
            return (String::new(), None);
        }
        let is_response_item = row.get("type").and_then(Value::as_str) == Some("response_item");
        if thread_id.is_empty()
            && !is_response_item
            && let Some(id) = row
                .pointer("/payload/session_id")
                .or_else(|| row.pointer("/payload/id"))
                .or_else(|| row.get("session_id"))
                .or_else(|| row.get("id"))
                .and_then(Value::as_str)
            && !id.is_empty()
        {
            thread_id = id.to_owned();
        }
        if cwd.is_none()
            && let Some(dir) = row
                .pointer("/payload/cwd")
                .or_else(|| row.get("cwd"))
                .and_then(Value::as_str)
            && !dir.is_empty()
        {
            cwd = Some(PathBuf::from(dir));
        }
        if !thread_id.is_empty() && cwd.is_some() {
            break;
        }
    }
    if thread_id.is_empty() {
        let stem = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if let Some(rest) = stem.strip_prefix("rollout-")
            && let Some(tail) = rest.get(rest.len().saturating_sub(36)..)
            && tail.len() == 36
        {
            thread_id = tail.to_owned();
        } else {
            thread_id = stem.to_owned();
        }
    }
    (thread_id, cwd)
}

fn rollout_is_subagent(row: &Value) -> bool {
    row.pointer("/payload/source/subagent")
        .is_some_and(Value::is_object)
        || row
            .pointer("/payload/thread_source")
            .and_then(Value::as_str)
            == Some("subagent")
        || row.pointer("/payload/parent_thread_id").is_some()
}

/// Return the default Usage discovery root with its legacy lexical spelling.
pub fn usage_transcript_root(home: &Path) -> PathBuf {
    home.join(".codex/sessions")
}

/// Return the trailing filename bytes for Usage to validate as a UUID.
/// Usage keys are inferred from the filename regardless of rollout metadata.
pub fn usage_rollout_uuid_candidate(name: &str) -> Option<&str> {
    if !name.starts_with("rollout-") {
        return None;
    }
    let stem = name.strip_suffix(".jsonl")?;
    stem.get(stem.len().saturating_sub(36)..)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rollout_route_metadata_uses_only_the_first_twenty_lines() {
        let mut head = "\n".repeat(19);
        head.push_str(
            "{\"session_id\":\"twentieth\"}\n{\"payload\":{\"parent_thread_id\":null}}\n",
        );
        assert_eq!(
            rollout_route_metadata(Path::new("fallback.jsonl"), &head),
            ("twentieth".into(), None)
        );
    }

    #[test]
    fn usage_rollout_candidate_keeps_case_and_checks_the_byte_boundary() {
        for (name, candidate) in [
            (
                "rollout-extra-ABCDEF01-2345-4678-8ABC-DEF012345678.jsonl",
                Some("ABCDEF01-2345-4678-8ABC-DEF012345678"),
            ),
            ("rollout-short.jsonl", Some("rollout-short")),
            ("rollout-é12345678901234567890123456789012345.jsonl", None),
            ("other-ABCDEF01-2345-4678-8ABC-DEF012345678.jsonl", None),
            ("rollout-ABCDEF01-2345-4678-8ABC-DEF012345678.JSONL", None),
        ] {
            assert_eq!(usage_rollout_uuid_candidate(name), candidate);
        }
    }
}
