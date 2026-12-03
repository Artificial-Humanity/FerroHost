use ferrohost_contracts::is_horizontal_rule_line;

use crate::ClaudeTerminalAdapter;

const PASTE_MARKER: &str = "[Pasted text";
const COMPACT_PASTE_MARKER: &str = "[Pastedtext#";
const LINE_SUFFIXES: [&str; 2] = ["lines]", "line]"];

/// Line-count evidence from a Claude paste marker that may still be drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialPasteMarker {
    AwaitingLineCount,
    LineCount(usize),
}

impl ClaudeTerminalAdapter {
    /// Look for the native interruption hint in the footer below the last rule.
    pub fn is_main_turn_busy(lines: &[&str]) -> bool {
        framed_footer(lines).is_some_and(main_turn_busy)
    }

    /// Check the first suffix cell of a prompt row selected by the caller.
    pub fn prompt_suffix_starts_at_column(prompt: &str, col: u16) -> bool {
        let trimmed = prompt.trim_start_matches(' ');
        let Some(suffix) = trimmed
            .strip_prefix("❯ ")
            .or_else(|| trimmed.strip_prefix("❯\u{a0}"))
        else {
            return false;
        };
        usize::from(col) == prompt.len() - trimmed.len() + 2
            && suffix.starts_with(|c: char| !c.is_whitespace())
    }

    /// Find the literal marker opener anywhere in the supplied text.
    pub fn contains_paste_marker(text: &str) -> bool {
        text.contains(PASTE_MARKER)
    }

    /// Check for the literal marker opener at the start of the supplied text.
    pub fn starts_with_paste_marker(text: &str) -> bool {
        text.starts_with(PASTE_MARKER)
    }

    /// Parse a complete compact marker and return its line count and untouched remainder.
    pub fn strip_compact_paste_marker(compact: &str) -> Option<(usize, &str)> {
        let (id, count, tail) = compact_paste_marker_fields(compact)?;
        if id.parse::<usize>().ok()? == 0 {
            return None;
        }
        let count = count.parse::<usize>().ok()?;
        if count == 0 {
            return None;
        }
        let rest = LINE_SUFFIXES
            .into_iter()
            .find_map(|suffix| tail.strip_prefix(suffix))?;
        Some((count, rest))
    }

    /// Recognize a compact marker being drawn, including a fully drawn suffix.
    /// The ID only needs to be an ASCII digit run. The caller checks line-count ownership.
    pub fn partial_compact_paste_marker(compact: &str) -> Option<PartialPasteMarker> {
        let (_, count, tail) = compact_paste_marker_fields(compact)?;
        if count.is_empty() && tail.is_empty() {
            return Some(PartialPasteMarker::AwaitingLineCount);
        }
        if LINE_SUFFIXES
            .into_iter()
            .any(|suffix| suffix.starts_with(tail))
        {
            return count.parse().ok().map(PartialPasteMarker::LineCount);
        }
        None
    }

    /// Recognize a background-agent panel with no evidence of a running main turn.
    /// The caller must still locate the composer and confirm that it holds no draft or dialog.
    pub fn has_background_wait(lines: &[&str]) -> bool {
        framed_footer(lines)
            .is_some_and(|footer| has_background_panel(footer) && !main_turn_busy(footer))
    }

    /// Return the status rows below a known composer rule, excluding a verified panel.
    /// Unrecognized agent rows make the footer ambiguous.
    pub fn composer_footer_rows<'a>(footer: &'a [&'a str]) -> Option<&'a [&'a str]> {
        let status_rows = if has_background_panel(footer) {
            &footer[..1]
        } else {
            footer
        };
        let ambiguous = status_rows
            .iter()
            .any(|line| line.trim_start().starts_with(['●', '◯']));
        (!ambiguous).then_some(status_rows)
    }
}

fn compact_paste_marker_fields(compact: &str) -> Option<(&str, &str, &str)> {
    let after_open = compact.strip_prefix(COMPACT_PASTE_MARKER)?;
    let (id, after_id) = after_open.split_at(ascii_digit_run_len(after_open));
    if id.is_empty() {
        return None;
    }
    let after_plus = after_id.strip_prefix('+')?;
    let (count, tail) = after_plus.split_at(ascii_digit_run_len(after_plus));
    Some((id, count, tail))
}

fn ascii_digit_run_len(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

fn framed_footer<'a>(lines: &'a [&'a str]) -> Option<&'a [&'a str]> {
    let bottom = lines
        .iter()
        .rposition(|line| is_horizontal_rule_line(line))?;
    Some(&lines[bottom + 1..])
}

fn main_turn_busy(footer: &[&str]) -> bool {
    footer.iter().any(|line| line.contains("esc to interrupt"))
}

// Match the captured panel shape from #545: a nonempty status row, blank, exact main row,
// and then only agent or blank rows.
fn has_background_panel(footer: &[&str]) -> bool {
    let [status, blank, main, agents @ ..] = footer else {
        return false;
    };
    !status.trim().is_empty()
        && blank.trim().is_empty()
        && main.trim() == "● main"
        && agents
            .iter()
            .all(|line| line.trim().is_empty() || line.trim_start().starts_with("◯ "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_marker_opener_is_literal_and_has_distinct_prefix_and_contains_checks() {
        for (text, prefix, contains) in [
            ("[Pasted text", true, true),
            (" [Pasted text", false, true),
            ("x[Pasted text", false, true),
            ("[Pasted te\x1b[0mxt", false, false),
            ("[Pasted Text", false, false),
            ("[Pastedtext", false, false),
            ("[Pasted Content", false, false),
        ] {
            assert_eq!(
                ClaudeTerminalAdapter::starts_with_paste_marker(text),
                prefix
            );
            assert_eq!(ClaudeTerminalAdapter::contains_paste_marker(text), contains);
        }
    }

    #[test]
    fn main_turn_busy_uses_the_entire_footer_and_ignores_scrollback() {
        let rule = "────────────────────";
        let mut rows = [
            "Working · esc to interrupt",
            rule,
            "❯ ",
            rule,
            "  ← 1 agent · ↓ to manage",
            "",
            "  ● main",
            "  ◯ background agent",
        ];
        assert!(!ClaudeTerminalAdapter::is_main_turn_busy(&rows));
        assert!(ClaudeTerminalAdapter::has_background_wait(&rows));

        rows[7] = "  ◯ background agent · esc to interrupt";
        assert!(ClaudeTerminalAdapter::is_main_turn_busy(&rows));
        assert!(!ClaudeTerminalAdapter::has_background_wait(&rows));
        assert_eq!(
            ClaudeTerminalAdapter::composer_footer_rows(&rows[4..]),
            Some(&rows[4..5])
        );
    }
}
