use std::path::{Path, PathBuf};

use ferrohost_codex_terminal::extend_launch_options;
use ferrohost_contracts::argv::{is_plain_model_id, positional_prompt_argument};
use ferrohost_contracts::{
    ConfigEffectiveScope, VendorAdapterError, VendorConfigSpec, VendorLaunchPlan,
    VendorLaunchRequest,
};

use crate::{CODEX_BINARY, CODEX_BINARY_ENV_VAR};

/// Prepare a hosted Codex launch with the caller's compiled permission arguments.
/// The supplied vector is used verbatim, including when empty.
pub fn prepare_hosted_launch(
    request: &VendorLaunchRequest,
    permission_args: Vec<String>,
) -> Result<VendorLaunchPlan, VendorAdapterError> {
    let (model, effort) =
        validate_hosted_config(request.model.as_deref(), request.thinking_effort.as_deref())?;
    let home_dir = request.home_dir.as_deref();
    let binary = resolve_hosted_binary(home_dir);
    let argv = build_hosted_argv(
        &binary,
        &permission_args,
        request.remote_control,
        model.as_deref(),
        effort.as_deref(),
        &request.initial_prompt,
    );
    Ok(VendorLaunchPlan {
        vendor_id: CODEX_BINARY.to_owned(),
        binary,
        argv,
        env: build_hosted_env(home_dir),
        cwd: request.cwd.clone(),
        remote_control: request.remote_control,
        permission_args,
    })
}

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

fn build_hosted_env(home_dir: Option<&Path>) -> Vec<(String, String)> {
    // Injecting AGENT_PERSONA would give the shared app-server the first persona's
    // identity for every subsequent Codex session.
    let mut env = Vec::new();
    let home = home_dir
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from));
    if let Some(home) = home {
        let local_bin = home.join(".local").join("bin");
        let path = match std::env::var("PATH") {
            Ok(current) if !current.is_empty() => format!("{}:{current}", local_bin.display()),
            _ => format!("{}:/usr/local/bin:/usr/bin:/bin", local_bin.display()),
        };
        env.push(("PATH".to_owned(), path));
    }
    env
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

/// Validate hosted Codex settings and report when each setting takes effect.
pub fn validate_hosted_config_spec(
    model: Option<&str>,
    thinking_effort: Option<&str>,
) -> Result<VendorConfigSpec, VendorAdapterError> {
    let (normalized_model, normalized_thinking_effort) =
        validate_hosted_config(model, thinking_effort)?;
    Ok(VendorConfigSpec {
        normalized_model,
        normalized_thinking_effort,
        model_scope: ConfigEffectiveScope::NextTurn,
        thinking_effort_scope: ConfigEffectiveScope::NextTurn,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosted_argv_adds_the_shared_app_server_only_when_requested() {
        for (remote_control, remote_args) in
            [(false, &[][..]), (true, &["--remote", "unix://"][..])]
        {
            let argv = build_hosted_argv(
                "codex",
                &["-a".into(), "on-request".into()],
                remote_control,
                Some("test-model"),
                Some("medium"),
                "--hello",
            );
            let mut expected = vec!["codex", "-a", "on-request"];
            expected.extend_from_slice(remote_args);
            expected.extend([
                "--model",
                "test-model",
                "-c",
                "model_reasoning_effort=\"medium\"",
                "Prompt: --hello",
            ]);
            assert_eq!(argv, expected);
        }
    }
}
