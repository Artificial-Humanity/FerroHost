/// Classify only the known Claude project layout; unrelated files must never
/// be discarded as duplicate usage or legacy workflow journals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeWorkflowPath {
    Subagent { canonical: String, workflow: bool },
    Journal,
}
pub fn claude_workflow_path(path: &str) -> Option<ClaudeWorkflowPath> {
    let parts: Vec<_> = path
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    let i = parts
        .windows(2)
        .position(|w| w == [".claude", "projects"])?;
    let tail = &parts[i + 2..];
    if tail.len() < 4 || tail[2] != "subagents" {
        return None;
    }
    let uuid = tail[1];
    if uuid.len() != 36
        || uuid.bytes().enumerate().any(|(i, b)| {
            if [8, 13, 18, 23].contains(&i) {
                b != b'-'
            } else {
                !b.is_ascii_hexdigit()
            }
        })
    {
        return None;
    }
    let (file, workflow) = match &tail[3..] {
        [file] => (*file, false),
        ["workflows", wf, file] if wf.starts_with("wf_") => (*file, true),
        _ => return None,
    };
    if workflow && file == "journal.jsonl" {
        return Some(ClaudeWorkflowPath::Journal);
    }
    if !file.starts_with("agent-") || !file.ends_with(".jsonl") {
        return None;
    }
    let canonical = format!("{}/{}/{}/{}", parts[..i].join("/"), tail[0], uuid, file);
    Some(ClaudeWorkflowPath::Subagent {
        canonical,
        workflow,
    })
}
