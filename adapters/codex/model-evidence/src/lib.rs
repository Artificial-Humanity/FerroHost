//! Rollout settings and model-cache evidence written by Codex.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

/// The model cache the Codex CLI writes under a caller-selected home.
pub const DEFAULT_MODEL_CACHE_PATH: &str = ".codex/models_cache.json";

/// Models offered when the CLI cache is unavailable, in display order.
pub const BUILT_IN_MODEL_IDS: [&str; 5] = [
    "gpt-6.1-terra",
    "gpt-6.1-sol",
    "gpt-6-astra",
    "gpt-6-sol",
    "gpt-6-luna",
];

/// The model cache in an already selected Codex configuration directory.
pub fn model_cache_path(config_home: &Path) -> PathBuf {
    config_home.join("models_cache.json")
}

/// The native permission facts stated by a Codex rollout row.
#[derive(Debug, PartialEq, Eq)]
pub enum RolloutPermissionMode {
    Plan,
    Approval {
        policy: String,
        sandbox: Option<String>,
    },
}

/// Read the newest permission report in the supplied JSONL. An unusable report
/// on a stating row masks older reports. A plan collaboration mode wins over
/// the approval and sandbox fields on the same row.
pub fn latest_permission_mode(jsonl: &str) -> Option<RolloutPermissionMode> {
    jsonl
        .lines()
        .rev()
        .find_map(|line| {
            if !line.contains("approval_policy") && !line.contains("collaboration_mode") {
                return None;
            }
            let row: Value = serde_json::from_str(line.trim()).ok()?;
            if !matches!(
                row.get("type").and_then(Value::as_str),
                Some("turn_context" | "session_meta")
            ) {
                return None;
            }
            let payload = row.get("payload")?;
            let approval = payload.get("approval_policy");
            if approval.is_none() && payload.get("collaboration_mode").is_none() {
                return None;
            }
            if payload
                .pointer("/collaboration_mode/mode")
                .and_then(Value::as_str)
                .is_some_and(|mode| mode.eq_ignore_ascii_case("plan"))
            {
                return Some(Some(RolloutPermissionMode::Plan));
            }
            Some(approval.and_then(Value::as_str).map(|policy| {
                let sandbox = payload
                    .pointer("/sandbox_policy/type")
                    .or_else(|| payload.get("sandbox_policy"))
                    .or_else(|| payload.get("sandbox_mode"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                RolloutPermissionMode::Approval {
                    policy: policy.to_owned(),
                    sandbox,
                }
            }))
        })
        .flatten()
}

/// The model entries in a cache object, in file order.
pub fn model_rows(cache: &Map<String, Value>) -> Option<&[Value]> {
    cache.get("models")?.as_array().map(Vec::as_slice)
}

/// The fields shared by passive discovery and the native catalog.
pub struct ModelCacheRow<'a> {
    pub slug: Option<&'a str>,
    pub is_listed: bool,
    pub context_window: Option<&'a Value>,
}

impl<'a> ModelCacheRow<'a> {
    pub fn from_object(row: &'a Map<String, Value>) -> Self {
        Self {
            slug: row.get("slug").and_then(Value::as_str),
            is_listed: row.get("visibility").and_then(Value::as_str) == Some("list"),
            context_window: row.get("context_window"),
        }
    }
}

fn cache_rows(cache: &Value) -> impl Iterator<Item = ModelCacheRow<'_>> {
    cache
        .as_object()
        .and_then(model_rows)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .map(ModelCacheRow::from_object)
}

/// Listed nonempty slugs as written in the cache, with surrounding whitespace removed.
pub fn listed_model_slugs(cache: &Value) -> Vec<String> {
    cache_rows(cache)
        .filter(|row| row.is_listed)
        .filter_map(|row| row.slug.map(str::trim).filter(|slug| !slug.is_empty()))
        .map(ToOwned::to_owned)
        .collect()
}

/// The positive window on the first exact slug match, including hidden rows.
pub fn context_window_for_model(cache: &Value, model_id: &str) -> Option<u64> {
    cache_rows(cache)
        .find(|row| row.slug == Some(model_id))?
        .context_window?
        .as_u64()
        .filter(|&n| n > 0)
}

const MODEL_ID_MAX_CHARS: usize = 128;
const CODEX_EFFORT_MAX_CHARS: usize = 32;

fn plain_bounded_str(value: Option<&Value>, max_chars: usize) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| {
            !s.is_empty() && s.chars().count() <= max_chars && !s.chars().any(char::is_control)
        })
        .map(ToOwned::to_owned)
}

/// Per-session `(model, thinking_level)` from the newest Codex rollout lines. Each field is
/// the most recent valid value, found independently across rollout rows: a later row may
/// carry only one of them. Field paths identify a signal independently of record type.
/// A partial first line of a tail is skipped like any other malformed line.
pub fn rollout_settings(jsonl: &str) -> (Option<String>, Option<String>) {
    const MODEL_POINTERS: [&str; 4] = [
        "/payload/model",
        "/payload/thread_settings/model",
        "/payload/collaboration_mode/settings/model",
        "/payload/thread_settings/collaboration_mode/settings/model",
    ];
    const EFFORT_POINTERS: [&str; 6] = [
        "/payload/effort",
        "/payload/reasoning_effort",
        "/payload/collaboration_mode/settings/reasoning_effort",
        "/payload/thread_settings/effort",
        "/payload/thread_settings/reasoning_effort",
        "/payload/thread_settings/collaboration_mode/settings/reasoning_effort",
    ];
    let (mut model, mut effort) = (None, None);
    for line in jsonl.lines().rev() {
        if model.is_some() && effort.is_some() {
            break;
        }
        // Cheap prefilter: a line that names neither key cannot carry a value.
        if !line.contains("\"model\"") && !line.contains("effort") {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if model.is_none() {
            model = MODEL_POINTERS
                .iter()
                .find_map(|pointer| plain_bounded_str(val.pointer(pointer), MODEL_ID_MAX_CHARS));
        }
        if effort.is_none() {
            effort = EFFORT_POINTERS.iter().find_map(|pointer| {
                plain_bounded_str(val.pointer(pointer), CODEX_EFFORT_MAX_CHARS)
            });
        }
    }
    (model, effort)
}

/// The selected model and effort. A model supplied by config is a global default.
#[derive(Debug, PartialEq, Eq)]
pub struct ResolvedModel {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub model_is_default: bool,
}

/// Resolve decoded rollout settings against configured defaults.
pub fn resolve_model(
    (session_model, session_effort): (Option<String>, Option<String>),
    config_model: Option<&str>,
    config_effort: Option<&str>,
) -> ResolvedModel {
    let has_session_model = session_model.is_some();
    // A live rollout model without effort must not inherit the configured effort.
    let effort = session_effort.or_else(|| {
        config_effort
            .filter(|_| !has_session_model)
            .map(str::to_owned)
    });
    ResolvedModel {
        model: session_model.or_else(|| config_model.map(str::to_owned)),
        effort,
        model_is_default: !has_session_model && config_model.is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_relative_cache_matches_the_config_directory_cache() {
        let home = Path::new("home");
        assert_eq!(
            home.join(DEFAULT_MODEL_CACHE_PATH),
            model_cache_path(&home.join(".codex"))
        );
    }
}
