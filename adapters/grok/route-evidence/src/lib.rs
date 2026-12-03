//! Native Grok transcript and terminal route evidence.

use std::path::{Path, PathBuf};

mod headless_wire;
mod terminal_prompt;

pub use terminal_prompt::{GrokTerminalPromptRoute, terminal_prompt_envelope};

/// Session ID exported by the Grok harness.
pub const SESSION_ID_ENV: &str = "GROK_SESSION_ID";

/// Return the default Usage discovery root with its legacy lexical spelling.
pub fn usage_transcript_root(home: &Path) -> PathBuf {
    home.join(".grok/sessions")
}

/// Read the raw stem of a flat Usage transcript. The caller selects direct children.
pub fn usage_flat_transcript_stem(path: &Path) -> Option<&str> {
    if !path.file_name()?.to_str()?.ends_with(".jsonl") {
        return None;
    }
    path.file_stem()?.to_str()
}

/// Read the raw parent ID of an exact native history filename at any depth.
pub fn usage_directory_transcript_session_id(path: &Path) -> Option<&str> {
    if path.file_name()?.to_str()? != "chat_history.jsonl" {
        return None;
    }
    path.parent()?.file_name()?.to_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_flat_and_directory_transcripts_have_distinct_id_rules() {
        let direct_history = Path::new("sessions/chat_history.jsonl");
        assert_eq!(
            usage_flat_transcript_stem(direct_history),
            Some("chat_history")
        );
        assert_eq!(
            usage_directory_transcript_session_id(direct_history),
            Some("sessions")
        );
        assert_eq!(
            usage_flat_transcript_stem(Path::new("sessions/id.json")),
            None
        );
        assert_eq!(
            usage_directory_transcript_session_id(Path::new(
                "sessions/a/b/ raw id /chat_history.jsonl"
            )),
            Some(" raw id ")
        );
        for path in ["sessions/id/summary.json", "sessions/id/other.jsonl"] {
            assert_eq!(usage_directory_transcript_session_id(Path::new(path)), None);
        }
    }
}
