//! Claude transcript paths and recorded pane evidence.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Environment marker set by the Claude Code harness.
pub const CLI_MARKER_ENV: &str = "CLAUDECODE";

/// Session ID exported by the Claude Code harness.
pub const SESSION_ID_ENV: &str = "CLAUDE_SESSION_ID";

/// Native messaging socket path.
pub const MESSAGING_SOCKET_ENV: &str = "CLAUDE_CODE_MESSAGING_SOCKET";

/// Return the default Usage discovery root with its legacy lexical spelling.
pub fn usage_transcript_root(home: &Path) -> PathBuf {
    home.join(".claude/projects")
}

/// Read the raw stem of a Usage JSONL candidate at any depth under the root.
/// The collector decides whether a particular kind of JSONL file is counted.
pub fn usage_transcript_stem(path: &Path) -> Option<&str> {
    if !path.file_name()?.to_str()?.ends_with(".jsonl") {
        return None;
    }
    path.file_stem()?.to_str()
}

/// Read matching session IDs in directory order, leaving ID validation to the caller.
/// The reported pane suffix is evidence and can include nonnumeric pane names.
pub fn session_ids_for_reported_tmux_pane<'a>(
    home: &'a Path,
    pane: &'a str,
) -> impl Iterator<Item = String> + 'a {
    fs::read_dir(home.join(".claude").join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(move |entry| {
            let path = entry.path();
            if path.extension()?.to_str()? != "json" {
                return None;
            }
            let raw = fs::read_to_string(path).ok()?;
            let session: Value = serde_json::from_str(&raw).ok()?;
            let reported_pane = session.get("tmux")?.as_str()?.trim().rsplit('.').next()?;
            if reported_pane != pane {
                return None;
            }
            Some(session.get("sessionId")?.as_str()?.trim().to_owned())
        })
}

/// Enumerate one candidate per project-directory entry in native directory order.
/// The caller decides what kind of path and contents it accepts.
pub fn project_transcript_candidates(
    home: &Path,
    session_id: &str,
) -> impl Iterator<Item = PathBuf> {
    let file_name = format!("{session_id}.jsonl");
    fs::read_dir(home.join(".claude").join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(move |entry| entry.path().join(&file_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_transcript_stem_is_lexical_and_leaves_journal_policy_to_the_caller() {
        for (path, stem) in [
            ("p/s/subagents/ not-a-uuid .jsonl", Some(" not-a-uuid ")),
            ("p/s/workflows/w/journal.jsonl", Some("journal")),
            ("p/.jsonl", Some(".jsonl")),
            ("p/id.JSONL", None),
        ] {
            assert_eq!(usage_transcript_stem(Path::new(path)), stem);
        }
    }
}
