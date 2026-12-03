use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{reported_model, trimmed_nonblank};

/// The sidecars beside a native Grok chat history.
pub struct ContextSidecarPaths {
    pub signals: PathBuf,
    pub summary: PathBuf,
    pub usage: PathBuf,
}

fn session_dir(transcript: &Path) -> Option<&Path> {
    if transcript.file_name()?.to_str()? != "chat_history.jsonl" {
        return None;
    }
    transcript.parent()
}

fn summary_path(dir: &Path) -> PathBuf {
    dir.join("summary.json")
}

/// A native chat history has a summary beside it.
pub fn session_summary_path(transcript: &Path) -> Option<PathBuf> {
    session_dir(transcript).map(summary_path)
}

/// Locate the sidecars lexically. Their existence is left to the caller's file reader.
pub fn context_sidecar_paths(transcript: &Path) -> Option<ContextSidecarPaths> {
    let dir = session_dir(transcript)?;
    Some(ContextSidecarPaths {
        signals: dir.join("signals.json"),
        summary: summary_path(dir),
        usage: dir.join("usage.json"),
    })
}

/// A positive token count and the optional model and window reported for the session.
pub struct ContextObservation {
    pub used_tokens: u64,
    pub model_id: Option<String>,
    pub reported_max: Option<u64>,
}

/// Read sidecars for an exact native chat history path and resolve its context fields.
/// Read signals, summary, and usage in order, with each file independently optional.
pub fn read_context_observation(transcript: &Path) -> Option<ContextObservation> {
    let paths = context_sidecar_paths(transcript)?;
    let read_sidecar = |path: PathBuf| {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    };
    let signals = read_sidecar(paths.signals);
    let summary = read_sidecar(paths.summary);
    let usage = read_sidecar(paths.usage);
    context_observation(signals.as_ref(), summary.as_ref(), usage.as_ref())
}

/// Resolve fields from the native sidecars. A report needs a positive used-token count.
pub fn context_observation(
    signals: Option<&Value>,
    summary: Option<&Value>,
    usage: Option<&Value>,
) -> Option<ContextObservation> {
    let used_tokens = signals
        .and_then(|v| positive_tokens(v.get("contextTokensUsed")))
        .or_else(|| usage.and_then(|v| positive_tokens(v.pointer("/session/totalTokens"))))?;
    let model_id = summary
        .and_then(reported_model)
        .or_else(|| signals.and_then(|v| trimmed_nonblank(v.get("primaryModelId")?.as_str()?)));
    let reported_max = signals
        .and_then(|v| positive_tokens(v.get("contextWindowTokens")))
        .or_else(|| summary.and_then(|v| positive_tokens(v.get("context_window"))));
    Some(ContextObservation {
        used_tokens,
        model_id,
        reported_max,
    })
}

fn positive_tokens(value: Option<&Value>) -> Option<u64> {
    value.and_then(Value::as_u64).filter(|&n| n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_paths_preserve_the_lexical_parent_and_match_a_bare_history() {
        for parent in [Path::new(""), Path::new("elsewhere/../session %2F 雪")] {
            let transcript = parent.join("chat_history.jsonl");
            let paths = context_sidecar_paths(&transcript).unwrap();
            assert_eq!(
                paths.signals.as_os_str(),
                parent.join("signals.json").as_os_str()
            );
            assert_eq!(
                paths.summary.as_os_str(),
                parent.join("summary.json").as_os_str()
            );
            assert_eq!(
                paths.usage.as_os_str(),
                parent.join("usage.json").as_os_str()
            );
            assert!(context_sidecar_paths(&parent.join("Chat_History.jsonl")).is_none());
        }
    }
}
