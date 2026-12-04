//! Lexical Muse route evidence and native prompt planning.

use std::path::{Path, PathBuf};

use serde::Deserialize;

mod terminal_prompt;

pub use terminal_prompt::{MuseTerminalPromptRoute, terminal_prompt_envelope};

/// Canonical vendor name for Muse routes.
pub const VENDOR_ID: &str = "muse";

/// Prefix accepted before a native ID in legacy session lookups.
pub const LEGACY_SESSION_ID_PREFIX: &str = "muse-";

/// Persisted terminal binding, including the working directory outside the prompt projection.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersistedRoutePayload {
    pub cwd: Option<PathBuf>,
    pub tmux_target: Option<String>,
    pub tmux_pane: Option<String>,
}

/// Session ID exported by the Muse harness.
pub const SESSION_ID_ENV: &str = "MUSE_SESSION_ID";

const SESSION_TRANSCRIPT: &str = "session.jsonl";

/// Return the default Muse session root under the given home.
pub fn default_sessions_root(home: &Path) -> PathBuf {
    home.join(".local/share/muse/sessions")
}

/// Return the default directory-backed Muse transcript with native path separators.
pub fn default_transcript_path(home: &Path, session_id: &str) -> PathBuf {
    home.join(".local")
        .join("share")
        .join("muse")
        .join("sessions")
        .join(session_id)
        .join(SESSION_TRANSCRIPT)
}

/// Match the basename used by directory-backed Muse session transcripts.
pub fn is_session_transcript(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str()) == Some(SESSION_TRANSCRIPT)
}

/// The Usage ID comes from the immediate parent, including hidden or subagent directories.
pub fn usage_transcript_session_id(path: &Path) -> Option<&str> {
    if !is_session_transcript(path) {
        return None;
    }
    path.parent()?.file_name()?.to_str()
}

/// Match the versioned CLI prefix, with or without a suffix.
pub fn is_versioned_cli_basename(basename: &str) -> bool {
    basename.starts_with("muse-bin-")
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
