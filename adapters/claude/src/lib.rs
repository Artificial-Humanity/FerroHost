//! Claude Code catalog for FerroHost.

mod catalog;
mod doctor;

pub use catalog::ClaudeCatalogAdapter;
pub use doctor::{CLAUDE_HOSTED_SETTINGS, CLAUDE_MANAGED_DIR, ClaudeVersionAdapter};
