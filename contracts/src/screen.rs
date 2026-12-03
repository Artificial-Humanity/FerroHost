//! The `Screen` contract and its data: the startup prompts the host answers right after a
//! vendor CLI starts.
//!
//! `StartupPromptRule` moved from `fl_wire::vendor_adapter` (#635), which re-exports it.

use crate::adapter::Adapter;

/// Interactive startup modal or trust prompt that the host supervisor dismisses or accepts on
/// first launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupPromptRule {
    pub match_text: &'static str,
    pub response_keys: &'static str,
    pub warn_on_miss: bool,
}

/// The `Screen` contract. Phase 1 (#635) holds only the startup prompts; screen profiles and
/// screen classification come later.
pub trait Screen: Adapter {
    /// Interactive startup prompts to poll and answer right after spawning.
    fn startup_prompt_rules(&self) -> &[StartupPromptRule] {
        &[]
    }
}

fn is_box_drawing_rule_char(ch: char) -> bool {
    matches!(ch, '─' | '━' | '═')
}

/// Recognize a full-width or titled box-drawing divider in a normalized terminal row.
pub fn is_horizontal_rule_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.chars().any(char::is_control) {
        return false;
    }
    let total_chars = trimmed.chars().count();
    if total_chars < 8 {
        return false;
    }
    if trimmed.chars().all(is_box_drawing_rule_char) {
        return true;
    }
    let leading_box = trimmed
        .chars()
        .take_while(|&ch| is_box_drawing_rule_char(ch))
        .count();
    let ends_with_box = trimmed.chars().last().is_some_and(is_box_drawing_rule_char);
    let box_chars = trimmed
        .chars()
        .filter(|&ch| is_box_drawing_rule_char(ch))
        .count();
    leading_box >= 8 && ends_with_box && box_chars * 5 >= total_chars * 4
}
