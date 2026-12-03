//! Native model and token evidence from Muse transcript rows.

use serde_json::Value;

/// Return the most recent nonblank model ID in a session metadata row.
pub fn latest_model_id(transcript: &str) -> Option<String> {
    const METADATA_TYPE: &str = "runtime.session.metadata";
    transcript
        .lines()
        .rev()
        .filter(|line| line.contains(METADATA_TYPE))
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .filter(|row| row.get("payload_type").and_then(Value::as_str) == Some(METADATA_TYPE))
        .find_map(|row| {
            row.pointer("/payload/record/model_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|model| !model.is_empty())
                .map(str::to_owned)
        })
}

/// Evidence classification for an already parsed transcript row.
#[derive(Debug, PartialEq, Eq)]
pub enum CompletedUsage<'a> {
    OtherRow,
    MissingUsage,
    Observed(UsageObservation<'a>),
}

/// Token counts and the raw model label from a completed model call.
#[derive(Debug, PartialEq, Eq)]
pub struct UsageObservation<'a> {
    pub model: Option<&'a str>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
}

/// Read the optional unsigned counters reported by a `model_completed` event.
pub fn decode_completed_usage(row: &Value) -> CompletedUsage<'_> {
    let Some(event) = row.pointer("/payload/event") else {
        return CompletedUsage::OtherRow;
    };
    if event.get("kind").and_then(Value::as_str) != Some("model_completed") {
        return CompletedUsage::OtherRow;
    }
    let Some(usage) = event.get("usage").filter(|usage| usage.is_object()) else {
        return CompletedUsage::MissingUsage;
    };
    let counter = |key| usage.get(key).and_then(Value::as_u64);
    CompletedUsage::Observed(UsageObservation {
        model: event.get("model").and_then(Value::as_str),
        input: counter("input_tokens"),
        output: counter("output_tokens"),
        cache_read: counter("cache_read_tokens"),
        cache_write: counter("cache_write_tokens"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_usage_keeps_native_label_and_optional_unsigned_counters() {
        let row = serde_json::json!({"payload": {"event": {
            "kind": "model_completed",
            "model": " native label ",
            "usage": {"input_tokens": 0, "output_tokens": 1.5, "cache_read_tokens": 3},
        }}});
        assert_eq!(
            decode_completed_usage(&row),
            CompletedUsage::Observed(UsageObservation {
                model: Some(" native label "),
                input: Some(0),
                output: None,
                cache_read: Some(3),
                cache_write: None,
            }),
        );
        for (kind, expected) in [
            ("MODEL_COMPLETED", CompletedUsage::OtherRow),
            ("model_completed", CompletedUsage::MissingUsage),
        ] {
            let row = serde_json::json!({"payload": {"event": {"kind": kind, "usage": null}}});
            assert_eq!(decode_completed_usage(&row), expected);
        }
    }
}
