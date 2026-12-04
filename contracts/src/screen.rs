//! The `Screen` contract for startup prompts and native terminal observations.
//!
//! `StartupPromptRule` moved from `fl_wire::vendor_adapter` (#635), which re-exports it.

use crate::adapter::Adapter;

mod terminal_capture;

pub use terminal_capture::{ansi_stream_styles_ghost_text, normalize_terminal_screen};

/// Interactive startup modal or trust prompt that the host supervisor dismisses or accepts on
/// first launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupPromptRule {
    pub match_text: &'static str,
    pub response_keys: &'static str,
    pub warn_on_miss: bool,
}

/// Native observations about a normalized terminal capture. A caller can evaluate the
/// blocker and activity separately and apply its own delivery policy.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadinessEvidence {
    pub blocker: Option<ScreenBlockerEvidence>,
    pub activity: Option<ScreenActivityEvidence>,
}

/// Native blocker observed on a terminal capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenBlockerEvidence {
    SignIn,
    Dialog,
    /// Native dialog rows are present. The caller must corroborate the active dialog.
    DialogCandidate,
}

/// Native activity or composer observation relevant before sending input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenActivityEvidence {
    Busy,
    ComposerUnlocated,
}

/// Native layout of the terminal's input area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerGeometry {
    /// Horizontal rules frame the input area.
    RuleDelimited,
    /// A prompt marker starts the input area above the footer.
    PromptBeforeFooter,
}

/// Vendor interpretation of terminal screen text.
pub trait Screen: Adapter {
    /// Interactive startup prompts to poll and answer right after spawning.
    fn startup_prompt_rules(&self) -> &[StartupPromptRule] {
        &[]
    }

    /// Read vendor-specific facts from a capture whose terminal escapes and line endings the
    /// caller has normalized. `None` indicates unsupported observation. An empty
    /// `ReadinessEvidence` indicates that the adapter observed no relevant cues.
    fn readiness_evidence(&self, _normalized_screen: &str) -> Option<ReadinessEvidence> {
        None
    }
}

/// Strip indentation and the optional light then heavy left dialog border from a row.
pub fn strip_dialog_box_prefix(line: &str) -> &str {
    let text = line.trim_start();
    let text = text.strip_prefix('│').map_or(text, str::trim_start);
    text.strip_prefix('┃').map_or(text, str::trim_start)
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
