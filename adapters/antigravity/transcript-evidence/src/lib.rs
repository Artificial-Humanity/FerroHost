//! Native Antigravity display-text and step-index evidence.

use serde_json::Value;

/// What the native wrappers indicate about the unwrapped text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapperKind {
    Content,
    Ephemeral,
    NoOperatorText,
}

#[derive(Debug, PartialEq, Eq)]
pub struct WrappedText {
    pub content: String,
    pub kind: WrapperKind,
}

const WRAPPER_TAGS: [&str; 5] = [
    "user_request",
    "additional_metadata",
    "ephemeral_message",
    "user_settings_change",
    "context_summary",
];

/// Decode leading Antigravity wrappers. A tag quoted after ordinary text has no effect.
pub fn inspect_wrapper(text: &str) -> Option<WrappedText> {
    let head = text.trim_start();
    if !starts_with_wrapper(head) {
        return None;
    }

    // Classify the raw envelope before removing any metadata. It can contain an
    // ephemeral block that the display text does not keep. The summary rule counts
    // any request opener, even one quoted in a summary or lacking a close tag.
    let (from_ephemeral, summary_only) = {
        let lowercase = head.to_ascii_lowercase();
        let from_ephemeral = lowercase
            .split_once("<ephemeral_message>")
            .is_some_and(|(_, rest)| rest.contains("</ephemeral_message>"));
        let summary_only =
            lowercase.starts_with("<context_summary>") && !lowercase.contains("<user_request>");
        (from_ephemeral, summary_only)
    };

    let mut unwrapped = replace_blocks(text, "additional_metadata", |_| "");
    // Remove settings and summaries before looking for the request they might quote.
    unwrapped = replace_blocks(&unwrapped, "user_settings_change", |_| "");
    unwrapped = replace_blocks(&unwrapped, "context_summary", |_| "");
    unwrapped = replace_blocks(&unwrapped, "user_request", str::trim);
    unwrapped = replace_blocks(&unwrapped, "ephemeral_message", str::trim);
    let content = collapse_blank_runs(&unwrapped).trim().to_string();

    let kind = if content.is_empty() || summary_only {
        WrapperKind::NoOperatorText
    } else if from_ephemeral {
        WrapperKind::Ephemeral
    } else {
        WrapperKind::Content
    };
    Some(WrappedText { content, kind })
}

/// Recognize the visible Antigravity notice prefix in caller-trimmed text.
pub fn is_notice(text: &str) -> bool {
    text.starts_with("[Notice] ")
}

fn starts_with_wrapper(head: &str) -> bool {
    let bytes = head.as_bytes();
    WRAPPER_TAGS.iter().any(|tag| {
        bytes.len() >= tag.len() + 2
            && bytes[0] == b'<'
            && bytes[1..=tag.len()].eq_ignore_ascii_case(tag.as_bytes())
            && bytes[tag.len() + 1] == b'>'
    })
}

/// Replace each complete block, ignoring ASCII case and ending at the first close.
/// An opening tag with no closing tag is left as it is.
fn replace_blocks(text: &str, tag: &str, replace: impl Fn(&str) -> &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    // ASCII lowercasing keeps byte offsets, so indexes are valid in both strings.
    let lowered = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(rel_open) = lowered[cursor..].find(&open) {
        let open_at = cursor + rel_open;
        let inner_at = open_at + open.len();
        let Some(rel_close) = lowered[inner_at..].find(&close) else {
            break;
        };
        let close_at = inner_at + rel_close;
        out.push_str(&text[cursor..open_at]);
        out.push_str(replace(&text[inner_at..close_at]));
        cursor = close_at + close.len();
    }
    out.push_str(&text[cursor..]);
    out
}

fn collapse_blank_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = 0;
    for ch in text.chars() {
        if ch == '\n' {
            run += 1;
            if run <= 2 {
                out.push(ch);
            }
        } else {
            run = 0;
            out.push(ch);
        }
    }
    out
}

/// Only numeric, nonnegative integer step indexes identify transcript steps.
pub fn step_index(row: &Value) -> Option<u64> {
    row.get("step_index").and_then(Value::as_u64)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepObservation {
    pub index: u64,
    pub rewound: bool,
}

/// Tracks step indexes even in rows with no displayable content or token usage.
#[derive(Debug, Default)]
pub struct StepSequence {
    previous: Option<u64>,
}

impl StepSequence {
    pub fn observe(&mut self, row: &Value) -> Option<StepObservation> {
        let index = step_index(row)?;
        // Repeated step 0 or 1 starts a rewind. Higher repeats can be an update
        // to the same step, such as a command moving to the background.
        let rewound = self
            .previous
            .replace(index)
            .is_some_and(|prev| index < prev || (index <= 1 && index == prev));
        Some(StepObservation { index, rewound })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wrapper_classification_uses_the_original_envelope() {
        let inspect = |text| inspect_wrapper(text).unwrap();
        assert_eq!(
            inspect("<CONTEXT_SUMMARY>done</CONTEXT_SUMMARY> tail"),
            WrappedText {
                content: "tail".into(),
                kind: WrapperKind::NoOperatorText,
            }
        );
        assert_eq!(
            inspect("<CONTEXT_SUMMARY>quoted <USER_REQUEST></CONTEXT_SUMMARY> tail").kind,
            WrapperKind::Content
        );
        assert_eq!(
            inspect("<ADDITIONAL_METADATA><EPHEMERAL_MESSAGE>hidden</EPHEMERAL_MESSAGE></ADDITIONAL_METADATA>  🦀 ").kind,
            WrapperKind::Ephemeral
        );
        assert_eq!(
            inspect("<EPHEMERAL_MESSAGE>incomplete").kind,
            WrapperKind::Content
        );
        assert!(inspect_wrapper("quoted <USER_REQUEST>text</USER_REQUEST>").is_none());
    }

    #[test]
    fn steps_only_rewind_at_a_decrease_or_repeated_zero_or_one() {
        let mut sequence = StepSequence::default();
        for (index, rewound) in [
            (0, false),
            (1, false),
            (1, true),
            (12, false),
            (12, false),
            (0, true),
            (0, true),
        ] {
            assert_eq!(sequence.observe(&json!({"step_index": "0"})), None);
            assert_eq!(
                sequence.observe(&json!({"step_index": index})),
                Some(StepObservation { index, rewound })
            );
        }
    }
}
