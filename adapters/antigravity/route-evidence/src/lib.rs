//! Native Antigravity route, transcript, and quota request facts.

use std::path::{Path, PathBuf};

/// Canonical vendor name used in native hosted fallback session names.
pub const VENDOR_ID: &str = "antigravity";

const LEGACY_NAME: &str = "agy";

/// Environment marker set by the Antigravity harness.
pub const AGENT_ENV: &str = "ANTIGRAVITY_AGENT";

/// Conversation ID exported to an Antigravity session's subprocesses.
pub const CONVERSATION_ID_ENV: &str = "ANTIGRAVITY_CONVERSATION_ID";

/// Native language-server address.
pub const LS_ADDRESS_ENV: &str = "ANTIGRAVITY_LS_ADDRESS";

/// Native language-server CSRF token.
pub const CSRF_TOKEN_ENV: &str = "ANTIGRAVITY_CSRF_TOKEN";

/// Native agent API executable path.
pub const AGENTAPI_EXE_ENV: &str = "ANTIGRAVITY_AGENTAPI_EXE";

/// Native language-server procedures used to read account quota.
pub enum QuotaRpc {
    Summary,
    UserStatus,
}

impl QuotaRpc {
    /// Returns the procedure name and body expected by the language server.
    pub const fn request(self) -> (&'static str, &'static str) {
        let method = match self {
            Self::Summary => "RetrieveUserQuotaSummary",
            Self::UserStatus => "GetUserStatus",
        };
        (method, "{}")
    }
}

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

/// Return the default brain directory with its legacy lexical spelling.
pub fn brain_root(home: &Path) -> PathBuf {
    home.join(".gemini/antigravity-cli/brain")
}

pub use brain_root as usage_transcript_root;

/// A compact Usage transcript has an exact basename at any depth below the brain.
/// Its ID is the first component under the root, even for a file directly there.
pub fn usage_compact_transcript_session_id<'a>(root: &Path, path: &'a Path) -> Option<&'a str> {
    if path.file_name()?.to_str()? != "transcript.jsonl" {
        return None;
    }
    path.strip_prefix(root)
        .ok()?
        .components()
        .next()?
        .as_os_str()
        .to_str()
}

/// Build the compact transcript path from the raw conversation ID.
pub fn compact_transcript_path(home: &Path, conversation_id: &str) -> PathBuf {
    // Keep the component-wise joins so the reported path uses native separators.
    home.join(".gemini")
        .join("antigravity-cli")
        .join("brain")
        .join(conversation_id)
        .join(".system_generated")
        .join("logs")
        .join("transcript.jsonl")
}

pub use compact_transcript_path as host_fallback_transcript_path;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brain_root_keeps_legacy_separator_spelling() {
        let expected = if cfg!(windows) {
            r"custom-home\.gemini/antigravity-cli/brain"
        } else {
            "custom-home/.gemini/antigravity-cli/brain"
        };
        assert_eq!(
            brain_root(Path::new("custom-home")).as_os_str(),
            std::ffi::OsStr::new(expected)
        );
    }

    #[test]
    fn usage_compact_transcript_uses_exact_basename_and_first_component() {
        let root = Path::new("brain");
        for (path, id) in [
            (
                "brain/ raw id /unusual/logs/transcript.jsonl",
                Some(" raw id "),
            ),
            ("brain/transcript.jsonl", Some("transcript.jsonl")),
            ("brain/session/transcript_full.jsonl", None),
            ("brain/session/Transcript.jsonl", None),
            ("other/session/transcript.jsonl", None),
        ] {
            assert_eq!(
                usage_compact_transcript_session_id(root, Path::new(path)),
                id
            );
        }
    }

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
