use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use serde_json::Value;

use crate::{Adapter, RouteEnvelope};

/// Whether the caller allows a prompt to run outside the existing terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalPromptMode {
    Prompt,
    LiveOnly,
}

/// The adapter's choice when none of its terminal targets is reachable.
pub enum TerminalPromptFallback {
    Refuse(&'static str),
    Headless { executable: PathBuf },
}

/// Ordered terminal hints and fallback policy. Wire probes and authorizes delivery.
pub struct TerminalPromptPlan {
    pub targets: Vec<String>,
    pub fallback: TerminalPromptFallback,
}

/// Project an adapter-owned payload into a plan for a prompt to an admitted session.
pub trait TerminalPromptRoute: Adapter {
    /// A process-level override, independent of the admitted route data.
    fn headless_override_variable(&self) -> Option<&'static str> {
        None
    }

    fn plan_prompt(
        &self,
        route: &RouteEnvelope<Value>,
        mode: TerminalPromptMode,
        terminal_override_set: bool,
        headless_override: Option<&OsStr>,
    ) -> Result<TerminalPromptPlan, String>;

    fn headless_dialect(&self) -> Option<&dyn HeadlessWireDialect> {
        None
    }
}

/// Native CLI syntax used once Wire authorizes a headless fallback.
pub trait HeadlessWireDialect: Adapter {
    fn resume_argv(&self, native_id: &str, text: &str) -> Vec<String>;

    /// A single retry after a failed resume, using only the captured stderr as evidence.
    fn retry_argv(&self, _native_id: &str, _text: &str, _stderr: &str) -> Option<Vec<String>> {
        None
    }

    fn extra_environment(&self) -> Vec<(OsString, OsString)> {
        Vec::new()
    }
}
