//! Native Grok transcript and terminal route evidence.

use serde_json::Value;
use std::path::{Path, PathBuf};

mod headless_wire;
mod terminal_prompt;

pub use terminal_prompt::{GrokTerminalPromptRoute, terminal_prompt_envelope};

/// Session ID exported by the Grok harness.
pub const SESSION_ID_ENV: &str = "GROK_SESSION_ID";

const CHAT_HISTORY_TRANSCRIPT: &str = "chat_history.jsonl";

/// Return the default Grok sessions root with native path separators.
pub fn default_sessions_root(home: &Path) -> PathBuf {
    home.join(".grok").join("sessions")
}

/// Return the history path inside a caller-selected session directory.
pub fn session_history_path(session_dir: &Path) -> PathBuf {
    session_dir.join(CHAT_HISTORY_TRANSCRIPT)
}

/// Return the flat JSONL path for a session under the supplied root.
pub fn flat_transcript_path(sessions_root: &Path, session_id: &str) -> PathBuf {
    sessions_root.join(format!("{session_id}.jsonl"))
}

/// Match the exact basename of a directory-backed Grok history.
pub fn is_session_history(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str()) == Some(CHAT_HISTORY_TRANSCRIPT)
}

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
    if !is_session_history(path) {
        return None;
    }
    path.parent()?.file_name()?.to_str()
}

/// Read the headless marker in a summary record or the metadata of a flat session.
pub fn is_headless_record(raw: &str) -> bool {
    serde_json::from_str::<Value>(raw).is_ok_and(|record| {
        ["/session_kind", "/info/session_kind", "/sessionKind"]
            .iter()
            .filter_map(|pointer| record.pointer(pointer).and_then(Value::as_str))
            .any(|kind| kind.trim().eq_ignore_ascii_case("headless"))
    })
}

/// Native fields of a session summary before the caller validates or uses them.
pub struct SummaryMetadata<'a> {
    pub session_id: Option<&'a str>,
    pub cwd: Option<&'a Path>,
    pub updated_at: Option<&'a str>,
}

/// Select the first present key for each summary field, even when its value is unusable.
pub fn summary_metadata(summary: &Value) -> SummaryMetadata<'_> {
    let session_id = summary
        .pointer("/info/id")
        .or_else(|| summary.get("id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty());
    let cwd = summary
        .pointer("/info/cwd")
        .or_else(|| summary.get("cwd"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(Path::new);
    let updated_at = summary
        .get("updated_at")
        .or_else(|| summary.get("last_active_at"))
        .or_else(|| summary.get("created_at"))
        .and_then(Value::as_str);
    SummaryMetadata {
        session_id,
        cwd,
        updated_at,
    }
}

/// Candidate persona names from Grok's summary and title fields, in evidence order.
pub fn summary_persona_candidates(summary: &Value) -> impl Iterator<Item = &str> {
    ["session_summary", "generated_title", "last_turn_summary"]
        .into_iter()
        .filter_map(|field| {
            let text = summary.get(field)?.as_str()?.trim();
            let end = text
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .unwrap_or(text.len());
            let (first_word, rest) = text.split_at(end);
            if !first_word
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
            {
                return None;
            }
            let rest = rest.to_ascii_lowercase();
            (rest.starts_with(" registers ")
                || rest.starts_with(" registered")
                || rest.starts_with(" online"))
            .then_some(first_word)
        })
}

/// Whether the first system record in the supplied transcript window marks a subagent.
///
/// The caller chooses the scan window and projects the record into its existing text form.
pub fn first_system_message_is_subagent<'a>(
    lines: impl Iterator<Item = &'a str>,
    row_text: impl FnOnce(&Value) -> Option<String>,
) -> bool {
    let first_system_row = lines
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .find(|row| {
            let kind = row
                .get("type")
                .and_then(Value::as_str)
                .or_else(|| row.get("role").and_then(Value::as_str));
            matches!(kind, Some("system" | "SYSTEM"))
        });
    first_system_row
        .and_then(|row| row_text(&row))
        .is_some_and(|content| content.contains("You are a Grok Build subagent"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headless_summary_aliases_are_independent() {
        for raw in [
            r#"{"session_kind":"headless"}"#,
            r#"{"session_kind":"subagent","info":{"session_kind":" HEADLESS "}}"#,
            r#"{"session_kind":null,"info":{"session_kind":4},"sessionKind":"Headless"}"#,
        ] {
            assert!(is_headless_record(raw), "{raw}");
        }
        for raw in [
            r#"{"session_kind":"subagent"}"#,
            r#"{"sessionKind":"headless"}{"#,
        ] {
            assert!(!is_headless_record(raw), "{raw}");
        }
    }

    #[test]
    fn summary_keys_shadow_aliases_and_title_order_is_preserved() {
        let summary = serde_json::json!({
            "info": {"id": null, "cwd": "   "},
            "id": "shadowed", "cwd": "/shadowed",
            "updated_at": 4, "last_active_at": "shadowed",
            "session_summary": "  First ReGiStErEd here",
            "generated_title": "second registers here",
            "last_turn_summary": "  Third_3 ONLINE "
        });
        let metadata = summary_metadata(&summary);
        assert_eq!(metadata.session_id, None);
        assert_eq!(metadata.cwd, None);
        assert_eq!(metadata.updated_at, None);
        assert_eq!(
            summary_persona_candidates(&summary).collect::<Vec<_>>(),
            ["First", "Third_3"]
        );
    }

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
