//! Native Codex rollout envelope and response item evidence.

use serde_json::Value;

const RESPONSE_ITEM: &str = "response_item";
const MESSAGE: &str = "message";

/// A native response item envelope, including one with an unusable payload.
pub struct ResponseItem<'a> {
    payload: Option<&'a Value>,
}

/// Raw response fields that can carry user or command identity evidence.
pub enum IdentityInput<'a> {
    UserMessage(&'a Value),
    /// The fields `input`, `arguments`, `args`, and `command`, in that order.
    ToolInput([Option<&'a Value>; 4]),
}

impl<'a> ResponseItem<'a> {
    pub fn from_row(row: &'a Value) -> Option<Self> {
        (row.get("type").and_then(Value::as_str) == Some(RESPONSE_ITEM)).then(|| Self {
            payload: row.get("payload"),
        })
    }

    pub fn kind(&self) -> Option<&'a str> {
        self.payload.and_then(response_item_kind)
    }

    pub fn identity_input(&self) -> Option<IdentityInput<'a>> {
        let payload = self.payload?;
        match self.kind()? {
            MESSAGE if payload.get("role").and_then(Value::as_str) == Some("user") => {
                payload.get("content").map(IdentityInput::UserMessage)
            }
            kind if is_tool_call_kind(kind) => Some(IdentityInput::ToolInput(
                ["input", "arguments", "args", "command"].map(|key| payload.get(key)),
            )),
            _ => None,
        }
    }
}

/// Whether a kind names native tool output, regardless of the payload contents.
pub fn is_tool_output_kind(kind: &str) -> bool {
    matches!(kind, "custom_tool_call_output" | "function_call_output")
}

fn is_tool_call_kind(kind: &str) -> bool {
    matches!(kind, "custom_tool_call" | "function_call")
}

fn response_item_kind(payload: &Value) -> Option<&str> {
    payload.get("type").and_then(Value::as_str)
}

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

/// Classify a native message after the caller has joined its text parts.
/// Other roles are available for the caller's normal transcript handling.
pub fn rollout_message_role(role: &str, joined_text: &str) -> Option<&'static str> {
    match role {
        "developer" => Some("system"),
        "user" => {
            let text = joined_text.trim_start();
            if text.starts_with("# AGENTS.md instructions for ")
                || text.starts_with("<environment_context>")
                || text.starts_with("<INSTRUCTIONS>")
                || text.starts_with("<permissions instructions>")
            {
                Some("system")
            } else if text.starts_with("<user_shell_command>") {
                Some("tool")
            } else {
                Some("user")
            }
        }
        _ => None,
    }
}

/// Decode one rollout row. An unrecognized envelope returns `None`, so the
/// caller can try its generic JSONL parser. Recognized envelopes stay consumed
/// even if a payload is missing, malformed, or of an unsupported type.
pub fn rollout_record(row: &Value) -> Option<RolloutRecord<'_>> {
    match row.get("type").and_then(Value::as_str)? {
        "session_meta" | "turn_context" | "event_msg" => Some(RolloutRecord::Ignored),
        RESPONSE_ITEM => Some(
            row.get("payload")
                .map_or(RolloutRecord::Ignored, response_item),
        ),
        _ => None,
    }
}

fn response_item(payload: &Value) -> RolloutRecord<'_> {
    match response_item_kind(payload) {
        Some(MESSAGE) => RolloutRecord::Message {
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
        Some(kind) if is_tool_call_kind(kind) => {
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
        Some(kind) if is_tool_output_kind(kind) => payload
            .get("output")
            .map_or(RolloutRecord::Ignored, RolloutRecord::ToolOutput),
        _ => RolloutRecord::Ignored,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rollout_message_roles_apply_only_to_exact_roles_and_leading_markers() {
        for (role, text, expected) in [
            ("developer", "<user_shell_command>", Some("system")),
            ("Developer", "<user_shell_command>", None),
            ("User", "<user_shell_command>", None),
            ("user ", "<user_shell_command>", None),
            ("assistant", "<INSTRUCTIONS>", None),
            ("user", "# AGENTS.md instructions for /repo", Some("system")),
            ("user", "# AGENTS.md instructions for", Some("user")),
            ("user", "\u{2003}<environment_context>", Some("system")),
            ("user", "\n<INSTRUCTIONS>text", Some("system")),
            ("user", "<permissions instructions>", Some("system")),
            ("user", "<instructions>quoted", Some("user")),
            ("user", "quoted <INSTRUCTIONS>", Some("user")),
            ("user", "\t<user_shell_command>out", Some("tool")),
            ("user", "", Some("user")),
        ] {
            assert_eq!(
                rollout_message_role(role, text),
                expected,
                "{role:?} {text:?}"
            );
        }
    }

    #[test]
    fn identity_input_exposes_each_native_command_field_in_order() {
        let row = json!({
            "type": "response_item",
            "payload": {
                "type": "custom_tool_call",
                "input": null,
                "arguments": {"cmd": "nested"},
                "command": [false, 7]
            }
        });
        let item = ResponseItem::from_row(&row).unwrap();
        let Some(IdentityInput::ToolInput(fields)) = item.identity_input() else {
            panic!("expected native command fields");
        };
        assert_eq!(
            fields,
            [
                Some(&Value::Null),
                Some(&json!({"cmd": "nested"})),
                None,
                Some(&json!([false, 7]))
            ]
        );
    }
}
