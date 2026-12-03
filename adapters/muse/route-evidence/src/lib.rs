//! Lexical Muse transcript evidence.

use std::path::{Path, PathBuf};

/// Session ID exported by the Muse harness.
pub const SESSION_ID_ENV: &str = "MUSE_SESSION_ID";

const SESSION_TRANSCRIPT: &str = "session.jsonl";

/// Return the default Muse session root under the given home.
pub fn default_sessions_root(home: &Path) -> PathBuf {
    home.join(".local/share/muse/sessions")
}

/// The Usage ID comes from the immediate parent, including hidden or subagent directories.
pub fn usage_transcript_session_id(path: &Path) -> Option<&str> {
    if path.file_name()?.to_str()? != SESSION_TRANSCRIPT {
        return None;
    }
    path.parent()?.file_name()?.to_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_transcript_session_id_keeps_the_raw_parent() {
        for (path, id) in [
            (
                "sessions/.hidden/subagent id /session.jsonl",
                Some("subagent id "),
            ),
            ("sessions/.hidden/session.jsonl", Some(".hidden")),
            ("sessions/session.jsonl", Some("sessions")),
            ("sessions/flat.jsonl", None),
            ("session.jsonl", None),
        ] {
            assert_eq!(usage_transcript_session_id(Path::new(path)), id);
        }
    }
}
