//! Lexical paths and fields for native Grok model evidence.

use std::path::{Path, PathBuf};

use serde_json::Value;

pub fn config_path(home: &Path) -> PathBuf {
    home.join(".grok").join("config.toml")
}

pub fn model_cache_path(home: &Path) -> PathBuf {
    home.join(".grok").join("models_cache.json")
}

/// A native chat history has a summary beside it.
pub fn session_summary_path(transcript: &Path) -> Option<PathBuf> {
    if transcript.file_name()?.to_str()? != "chat_history.jsonl" {
        return None;
    }
    Some(transcript.parent()?.join("summary.json"))
}

/// The model reported by a session summary, with surrounding whitespace removed.
pub fn reported_model(summary: &Value) -> Option<String> {
    trimmed_nonblank(summary.get("current_model_id")?.as_str()?)
}

#[derive(Default)]
pub struct ModelDefaults {
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
}

/// Each valid field in `[models]` takes precedence over its top-level counterpart.
pub fn model_defaults(config: &toml::Table) -> ModelDefaults {
    let models = config.get("models").and_then(toml::Value::as_table);
    let setting = |key| {
        let read = |table: &toml::Table| trimmed_nonblank(table.get(key)?.as_str()?);
        models.and_then(read).or_else(|| read(config))
    };
    ModelDefaults {
        model: setting("default"),
        reasoning_effort: setting("default_reasoning_effort"),
    }
}

fn trimmed_nonblank(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// Model cache keys in map order. Only literal boolean true in `info.hidden` hides a row.
pub fn visible_model_ids(cache: &Value) -> Vec<String> {
    let Some(models) = cache.get("models").and_then(Value::as_object) else {
        return Vec::new();
    };
    models
        .iter()
        .filter(|(_, row)| row.pointer("/info/hidden").and_then(Value::as_bool) != Some(true))
        .map(|(id, _)| id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_the_native_names_lexically() {
        let home = Path::new("root").join("..").join("home %2F 雪");
        let grok = home.join(".grok");
        assert_eq!(
            config_path(&home).as_os_str(),
            grok.join("config.toml").as_os_str()
        );
        assert_eq!(
            model_cache_path(&home).as_os_str(),
            grok.join("models_cache.json").as_os_str()
        );

        let session = Path::new("other").join("..").join("session %2F 雪");
        assert_eq!(
            session_summary_path(&session.join("chat_history.jsonl"))
                .unwrap()
                .as_os_str(),
            session.join("summary.json").as_os_str()
        );
        assert_eq!(
            session_summary_path(Path::new("chat_history.jsonl")),
            Some(PathBuf::from("summary.json"))
        );
        assert_eq!(
            session_summary_path(&session.join("Chat_History.jsonl")),
            None
        );
        assert_eq!(session_summary_path(&session.join("other.jsonl")), None);
    }
}
