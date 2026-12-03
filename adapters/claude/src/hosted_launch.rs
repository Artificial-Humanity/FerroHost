use std::path::Path;

use ferrohost_claude_terminal::build_hosted_args;

use crate::{CLAUDE_BINARY, ClaudeHostedLaunch};

/// Resolve a hosted executable from the supplied override or selected home.
pub fn resolve_hosted_binary(
    binary_override: Option<&str>,
    home_dir: Option<&Path>,
    environment_home: Option<&Path>,
) -> String {
    if let Some(binary) = binary_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return binary.to_owned();
    }
    if let Some(home) = home_dir
        .filter(|path| !path.as_os_str().is_empty())
        .or(environment_home)
    {
        let candidate = home.join(".local").join("bin").join(CLAUDE_BINARY);
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }
    CLAUDE_BINARY.to_owned()
}

/// Render hosted argv with the selected executable, validated config and precompiled permissions.
pub fn build_hosted_argv(
    binary: &str,
    remote_control: bool,
    permission_args: &[String],
    model: Option<&str>,
    effort: Option<&str>,
    launch: ClaudeHostedLaunch<'_>,
) -> Vec<String> {
    let mut argv = vec![binary.to_owned()];
    argv.extend(build_hosted_args(
        remote_control,
        permission_args,
        model,
        effort,
        launch,
    ));
    argv
}
