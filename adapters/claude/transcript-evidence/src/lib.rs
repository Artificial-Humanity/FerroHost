//! Native token evidence from Claude assistant transcript rows.

use serde_json::Value;

/// Evidence classification for an already parsed transcript row.
#[derive(Debug, PartialEq, Eq)]
pub enum AssistantUsage<'a> {
    OtherRow,
    MissingUsage,
    Observed(UsageObservation<'a>),
}

/// The raw message identifier, model label, and optional unsigned counters.
#[derive(Debug, PartialEq, Eq)]
pub struct UsageObservation<'a> {
    pub message_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
}

/// Read usage evidence from a Claude assistant row.
pub fn decode_assistant_usage(row: &Value) -> AssistantUsage<'_> {
    if row.get("type").and_then(Value::as_str) != Some("assistant") {
        return AssistantUsage::OtherRow;
    }
    let Some(message) = row.get("message") else {
        return AssistantUsage::MissingUsage;
    };
    let Some(usage) = message.get("usage").filter(|usage| usage.is_object()) else {
        return AssistantUsage::MissingUsage;
    };
    let counter = |key| usage.get(key).and_then(Value::as_u64);
    AssistantUsage::Observed(UsageObservation {
        message_id: message.get("id").and_then(Value::as_str),
        model: message.get("model").and_then(Value::as_str),
        input: counter("input_tokens"),
        output: counter("output_tokens"),
        cache_read: counter("cache_read_input_tokens"),
        cache_write: counter("cache_creation_input_tokens"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn assistant_usage_keeps_raw_text_and_exact_unsigned_counters() {
        let row = json!({"type": "assistant", "message": {
            "id": " msg:1 ",
            "model": " native label ",
            "usage": {
                "input_tokens": 0,
                "output_tokens": u64::MAX,
                "cache_read_input_tokens": 1.5,
                "cache_creation_input_tokens": 7,
            },
        }});
        assert_eq!(
            decode_assistant_usage(&row),
            AssistantUsage::Observed(UsageObservation {
                message_id: Some(" msg:1 "),
                model: Some(" native label "),
                input: Some(0),
                output: Some(u64::MAX),
                cache_read: None,
                cache_write: Some(7),
            }),
        );
    }

    #[test]
    fn assistant_usage_distinguishes_partial_and_other_rows() {
        for row in [
            json!({"type": "assistant"}),
            json!({"type": "assistant", "message": {"usage": null}}),
            json!({"type": "assistant", "message": {"usage": []}}),
        ] {
            assert_eq!(decode_assistant_usage(&row), AssistantUsage::MissingUsage);
        }
        let other = json!({"type": "Assistant", "message": {"usage": {}}});
        assert_eq!(decode_assistant_usage(&other), AssistantUsage::OtherRow);

        let partial = json!({"type": "assistant", "message": {"id": 7, "usage": {}}});
        assert_eq!(
            decode_assistant_usage(&partial),
            AssistantUsage::Observed(UsageObservation {
                message_id: None,
                model: None,
                input: None,
                output: None,
                cache_read: None,
                cache_write: None,
            }),
        );
    }
}
