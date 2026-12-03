use std::path::{Path, PathBuf};

use ferrohost_codex_terminal::extend_launch_options;
use ferrohost_contracts::VendorAdapterError;
use ferrohost_contracts::argv::{is_plain_model_id, positional_prompt_argument};

use crate::{CODEX_BINARY, CODEX_BINARY_ENV_VAR};

/// Resolve the hosted executable from the binary override or the selected home.
pub fn resolve_hosted_binary(home_dir: Option<&Path>) -> String {
    if let Ok(binary) = std::env::var(CODEX_BINARY_ENV_VAR) {
        let binary = binary.trim();
        if !binary.is_empty() {
            return binary.to_owned();
        }
    }
    let home = home_dir
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from));
    if let Some(home) = home {
        let candidate = home.join(".local").join("bin").join(CODEX_BINARY);
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }
    CODEX_BINARY.to_owned()
}

fn is_plain_hosted_effort(effort: &str) -> bool {
    effort.len() <= 32
        && effort
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphanumeric())
        && effort
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Validate and normalize hosted model and reasoning effort tokens.
pub fn validate_hosted_config(
    model: Option<&str>,
    effort: Option<&str>,
) -> Result<(Option<String>, Option<String>), VendorAdapterError> {
    let model = match model.map(str::trim).filter(|value| !value.is_empty()) {
        Some(model) if is_plain_model_id(model) => Some(model.to_owned()),
        Some(bad) => {
            return Err(VendorAdapterError::InvalidConfig {
                vendor: CODEX_BINARY.into(),
                reason: format!(
                    "invalid Codex model id `{bad}`; must be a plain model identifier without context-window tags"
                ),
            });
        }
        None => None,
    };
    let effort = match effort.map(str::trim).filter(|value| !value.is_empty()) {
        Some(effort) if is_plain_hosted_effort(effort) => Some(effort.to_owned()),
        Some(bad) => {
            return Err(VendorAdapterError::InvalidConfig {
                vendor: CODEX_BINARY.into(),
                reason: format!("invalid Codex reasoning effort `{bad}`"),
            });
        }
        None => None,
    };
    Ok((model, effort))
}

/// Render hosted Codex argv with precompiled permissions and validated launch options.
pub fn build_hosted_argv(
    binary: &str,
    permission_args: &[String],
    remote_control: bool,
    model: Option<&str>,
    effort: Option<&str>,
    prompt: &str,
) -> Vec<String> {
    let mut argv = vec![binary.to_owned()];
    argv.extend(permission_args.iter().cloned());
    extend_launch_options(&mut argv, remote_control, model, effort);
    if !prompt.trim().is_empty() {
        argv.push(positional_prompt_argument(prompt));
    }
    argv
}
