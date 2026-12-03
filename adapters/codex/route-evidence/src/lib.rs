//! Lexical Codex transcript evidence.

use std::path::{Path, PathBuf};

/// Environment marker naming the Codex sandbox.
pub const SANDBOX_ENV: &str = "CODEX_SANDBOX";

/// Thread ID exported by the Codex harness.
pub const THREAD_ID_ENV: &str = "CODEX_THREAD_ID";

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
