//! Native Codex rollout envelope and response item evidence.

use serde_json::Value;

/// Fields of a recognized Codex rollout record, before caller normalization.
#[derive(Debug, PartialEq)]
pub enum RolloutRecord<'a> {
    /// A recognized envelope with no supported transcript fields.
    Ignored,
    Message {
        role: &'a str,
        content: Option<&'a Value>,
    },
    Reasoning(Vec<&'a str>),
    ToolCall {
        name: &'a str,
        arguments: Option<&'a Value>,
    },
    ToolOutput(&'a Value),
}

/// Decode one rollout row. An unrecognized envelope returns `None`, so the
/// caller can try its generic JSONL parser. Recognized envelopes stay consumed
/// even if a payload is missing, malformed, or of an unsupported type.
pub fn rollout_record(row: &Value) -> Option<RolloutRecord<'_>> {
    match row.get("type").and_then(Value::as_str)? {
        "session_meta" | "turn_context" | "event_msg" => Some(RolloutRecord::Ignored),
        "response_item" => Some(
            row.get("payload")
                .map_or(RolloutRecord::Ignored, response_item),
        ),
        _ => None,
    }
}

fn response_item(payload: &Value) -> RolloutRecord<'_> {
    match payload.get("type").and_then(Value::as_str) {
        Some("message") => RolloutRecord::Message {
            role: payload
                .get("role")
                .and_then(Value::as_str)
                .unwrap_or("assistant"),
            content: payload.get("content"),
        },
        Some("reasoning") => {
            let summary = payload
                .get("summary")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| {
                    item.as_str()
                        .or_else(|| item.get("text").and_then(Value::as_str))
                })
                .filter(|text| !text.trim().is_empty())
                .collect();
            RolloutRecord::Reasoning(summary)
        }
        Some("custom_tool_call" | "function_call") => {
            let name = payload
                .get("name")
                .or_else(|| payload.get("tool_name"))
                .or_else(|| payload.pointer("/function/name"))
                .and_then(Value::as_str);
            let Some(name) = name else {
                return RolloutRecord::Ignored;
            };
            let arguments = payload
                .get("arguments")
                .or_else(|| payload.get("input"))
                .or_else(|| payload.get("args"))
                .or_else(|| payload.pointer("/function/arguments"));
            RolloutRecord::ToolCall { name, arguments }
        }
        Some("custom_tool_call_output" | "function_call_output") => payload
            .get("output")
            .map_or(RolloutRecord::Ignored, RolloutRecord::ToolOutput),
        _ => RolloutRecord::Ignored,
    }
}
