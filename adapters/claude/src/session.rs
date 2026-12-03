use std::fs;

use ferrohost_claude_terminal::{CLAUDE_BINARY, validate_session_id};
use ferrohost_contracts::{Adapter, Session, TeardownOutcome, TeardownTarget, VendorAdapterError};

/// Native archive operation for an explicitly selected Claude transcript.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudeSessionAdapter;

impl Adapter for ClaudeSessionAdapter {
    fn vendor_id(&self) -> &'static str {
        CLAUDE_BINARY
    }
}

impl Session for ClaudeSessionAdapter {
    fn archive(&self, target: &TeardownTarget) -> Result<TeardownOutcome, VendorAdapterError> {
        let raw_sid = target.vendor_session_id.as_deref().unwrap_or("");
        let session_id = validate_session_id(raw_sid, "archive")?;

        let Some(home) = target
            .home_dir
            .as_deref()
            .filter(|p| !p.as_os_str().is_empty())
        else {
            return Ok(TeardownOutcome::AlreadyAbsent);
        };

        let projects_dir = home.join(".claude").join("projects");
        let archived_root = home.join(".claude").join("archived");
        let target_file = format!("{session_id}.jsonl");
        let mut archived_any = false;

        if let Ok(entries) = fs::read_dir(&projects_dir) {
            for entry in entries.flatten() {
                let proj_path = entry.path();
                if !proj_path.is_dir() {
                    continue;
                }
                let src = proj_path.join(&target_file);
                if !src.is_file() {
                    continue;
                }
                let slug = entry.file_name();
                let dst_dir = archived_root.join(slug);
                fs::create_dir_all(&dst_dir).map_err(|e| VendorAdapterError::Transport {
                    vendor: CLAUDE_BINARY.into(),
                    reason: format!(
                        "failed to create archive directory {}: {e}",
                        dst_dir.display()
                    ),
                })?;
                let dst = dst_dir.join(&target_file);
                fs::rename(&src, &dst).map_err(|e| VendorAdapterError::Transport {
                    vendor: CLAUDE_BINARY.into(),
                    reason: format!(
                        "failed to archive Claude transcript {} to {}: {e}",
                        src.display(),
                        dst.display()
                    ),
                })?;
                archived_any = true;
            }
        }

        if archived_any {
            Ok(TeardownOutcome::Completed)
        } else {
            Ok(TeardownOutcome::AlreadyAbsent)
        }
    }
}
