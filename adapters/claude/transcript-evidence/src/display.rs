//! Display markers emitted by the Claude transcript writer.

use serde_json::Value;

/// Whether the record type describes harness traffic in the transcript display.
pub fn is_harness_record(row: &Value) -> bool {
    row.get("type").and_then(Value::as_str).is_some_and(|kind| {
        kind.starts_with("api-request")
            || matches!(
                kind,
                "attachment"
                    | "queue-operation"
                    | "last-prompt"
                    | "file-history-snapshot"
                    | "mode"
                    | "permission-mode"
                    | "atis-latch"
                    | "bridge-session"
                    | "ai-title"
                    | "tools-used"
            )
    })
}

/// Whether Claude flagged this row as a post-compaction summary.
pub fn is_compact_summary(row: &Value) -> bool {
    row.get("isCompactSummary").and_then(Value::as_bool) == Some(true)
}

/// Whether Claude supplied the synthetic-turn marker, regardless of value.
pub fn has_synthetic_reason(row: &Value) -> bool {
    row.get("synthetic_reason").is_some()
}

/// Whether the raw content is a nonempty list of tool results.
/// A present top-level content field takes precedence over nested message content.
pub fn has_only_tool_results(row: &Value) -> bool {
    let raw_content = row
        .get("content")
        .or_else(|| row.pointer("/message/content"));
    raw_content.and_then(Value::as_array).is_some_and(|items| {
        !items.is_empty()
            && items
                .iter()
                .all(|item| item.get("type").and_then(Value::as_str) == Some("tool_result"))
    })
}

/// Openers of Claude Code transcript user turns that the harness, not the operator, wrote.
/// A turn whose text starts with one is a system notice.
const SYSTEM_NOTICE_OPENERS: [&str; 5] = [
    "<task-notification>",
    "<local-command-caveat>",
    "<local-command-stdout>",
    "[SYSTEM NOTIFICATION - NOT USER INPUT]",
    // The summary Claude Code writes after a `/compact` boundary.
    "This session is being continued from a previous conversation",
];

/// Whether the text begins with a Claude harness notice after leading whitespace.
pub fn starts_with_system_notice_opener(text: &str) -> bool {
    let text = text.trim_start();
    SYSTEM_NOTICE_OPENERS
        .iter()
        .any(|opener| text.starts_with(opener))
}

/// How a tag's text is found in a string.
enum TagText<'a> {
    Absent,
    /// An open tag with no close tag after it.
    Unterminated,
    Closed(&'a str),
}

/// The text between the first `<tag>` and the next `</tag>`. One forward search per tag.
fn tag_text<'a>(text: &'a str, tag: &str) -> TagText<'a> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(start) = text.find(&open) else {
        return TagText::Absent;
    };
    let inner = &text[start + open.len()..];
    match inner.find(&close) {
        Some(end) => TagText::Closed(&inner[..end]),
        None => TagText::Unterminated,
    }
}

/// The command a Claude Code slash-command wrapper stands for, such as `/compact` or
/// `/compact focus on auth`. Claude Code records `<command-name>/compact</command-name>
/// <command-message>compact</command-message><command-args></command-args>` as a user
/// turn. `None` when the text does not START with a `<command-name>` or `<command-message>`
/// tag (so prose that only quotes the tag stays as written), or when a tag it needs is
/// unterminated or empty.
pub fn slash_command_text(text: &str) -> Option<String> {
    let text = text.trim_start();
    if !(text.starts_with("<command-name>") || text.starts_with("<command-message>")) {
        return None;
    }
    let name = match tag_text(text, "command-name") {
        TagText::Closed(name) if !name.trim().is_empty() => name.trim().to_string(),
        TagText::Unterminated => return None,
        _ => match tag_text(text, "command-message") {
            TagText::Closed(message) if !message.trim().is_empty() => {
                let message = message.trim();
                if message.starts_with('/') {
                    message.to_string()
                } else {
                    format!("/{message}")
                }
            }
            _ => return None,
        },
    };
    match tag_text(text, "command-args") {
        TagText::Unterminated => None,
        TagText::Closed(args) if !args.trim().is_empty() => Some(format!("{name} {}", args.trim())),
        TagText::Closed(_) | TagText::Absent => Some(name),
    }
}
