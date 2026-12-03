//! Lexical Antigravity route evidence for hosted fallback.

use std::path::{Path, PathBuf};

/// Canonical vendor name used in native hosted fallback session names.
pub const VENDOR_ID: &str = "antigravity";

const LEGACY_NAME: &str = "agy";

/// Read a legacy persona hint from the native conversation ID.
pub fn host_fallback_persona_hint(conversation_id: &str) -> Option<&str> {
    let conversation_id = conversation_id.trim();
    let matches_vendor =
        |part: &str| part.eq_ignore_ascii_case(VENDOR_ID) || part.eq_ignore_ascii_case(LEGACY_NAME);
    if let Some((first, second)) = conversation_id.split_once(['.', ':']) {
        if matches_vendor(second) {
            return Some(first);
        }
        return matches_vendor(first).then_some(second);
    }
    conversation_id.strip_prefix(LEGACY_NAME)?.strip_prefix('-')
}

/// Build the compact transcript path from the raw conversation ID.
pub fn host_fallback_transcript_path(home: &Path, conversation_id: &str) -> PathBuf {
    home.join(".gemini")
        .join("antigravity-cli")
        .join("brain")
        .join(conversation_id)
        .join(".system_generated")
        .join("logs")
        .join("transcript.jsonl")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_fallback_persona_hints_preserve_legacy_spelling_and_precedence() {
        for (conversation_id, expected) in [
            (" Feira.AgY ", Some("Feira")),
            ("ANTIGRAVITY:Feira", Some("Feira")),
            ("agy:antigravity", Some("agy")),
            ("agy:Feira.other", Some("Feira.other")),
            ("agy-Feira:antigravity", Some("agy-Feira")),
            ("Feira .agy", Some("Feira ")),
            ("Feira. agy", None),
            ("agy:", Some("")),
            (":agy", Some("")),
            (" agy-Feira ", Some("Feira")),
            ("AGY-Feira", None),
            ("agy-Feira.other", None),
            ("unqualified", None),
        ] {
            assert_eq!(host_fallback_persona_hint(conversation_id), expected);
        }
    }

    #[test]
    fn hosted_fallback_transcript_path_keeps_the_raw_conversation_id() {
        let expected = if cfg!(windows) {
            r"custom-home\.gemini\antigravity-cli\brain\ trace-identity \.system_generated\logs\transcript.jsonl"
        } else {
            "custom-home/.gemini/antigravity-cli/brain/ trace-identity /.system_generated/logs/transcript.jsonl"
        };
        assert_eq!(
            host_fallback_transcript_path(Path::new("custom-home"), " trace-identity ").as_os_str(),
            std::ffi::OsStr::new(expected)
        );
    }
}
