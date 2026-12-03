//! Lexical Claude transcript evidence.

use std::path::{Path, PathBuf};

/// Return the default Usage discovery root with its legacy lexical spelling.
pub fn usage_transcript_root(home: &Path) -> PathBuf {
    home.join(".claude/projects")
}

/// Read the raw stem of a Usage JSONL candidate at any depth under the root.
/// The collector decides whether a particular kind of JSONL file is counted.
pub fn usage_transcript_stem(path: &Path) -> Option<&str> {
    if !path.file_name()?.to_str()?.ends_with(".jsonl") {
        return None;
    }
    path.file_stem()?.to_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_transcript_stem_is_lexical_and_leaves_journal_policy_to_the_caller() {
        for (path, stem) in [
            ("p/s/subagents/ not-a-uuid .jsonl", Some(" not-a-uuid ")),
            ("p/s/workflows/w/journal.jsonl", Some("journal")),
            ("p/.jsonl", Some(".jsonl")),
            ("p/id.JSONL", None),
        ] {
            assert_eq!(usage_transcript_stem(Path::new(path)), stem);
        }
    }
}
