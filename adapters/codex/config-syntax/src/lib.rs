//! Codex launch configuration names and read-only trust interpretation.
//! Callers choose the inputs, resolve the project and read the configuration.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

pub const HOME_ENV: &str = "CODEX_HOME";

/// Resolve the configuration directory for a launch. Relative directory inputs are
/// resolved from the caller's base. The override precedes ambient home, but an
/// explicit Codex home takes precedence over both.
pub fn launch_config_home(
    base: &Path,
    explicit: Option<&OsStr>,
    home_override: Option<&Path>,
    home: Option<&OsStr>,
) -> Result<PathBuf, &'static str> {
    let home = explicit
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| home_override.map(|home| home.join(".codex")))
        .or_else(|| {
            home.filter(|value| !value.is_empty())
                .map(|home| Path::new(home).join(".codex"))
        })
        .ok_or("Codex trust check requires CODEX_HOME or HOME to locate config.toml")?;
    Ok(base.join(home))
}

pub fn config_path(config_home: &Path) -> PathBuf {
    config_home.join("config.toml")
}

/// Returns the default Codex configuration path under a caller-selected home.
pub fn default_home_config_path(home: &Path) -> PathBuf {
    home.join(".codex/config.toml")
}

/// The first configured candidate determines trust, including when the entry
/// is malformed or specifies a denial. Candidate order is supplied by the caller.
pub fn trusted_project_key<'a>(
    text: &str,
    keys: impl IntoIterator<Item = &'a Path>,
) -> Result<&'a Path, String> {
    let config = text.parse::<toml::Table>().map_err(|error| {
        let at = error.span().map_or(0, |span| span.start).min(text.len());
        let line = text.as_bytes()[..at]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
            + 1;
        format!("is not valid TOML (line {line})")
    })?;
    let projects = config.get("projects").and_then(toml::Value::as_table);
    for key in keys {
        if let Some(entry) = key.to_str().and_then(|key| projects?.get(key)) {
            if entry.get("trust_level").and_then(toml::Value::as_str) == Some("trusted") {
                return Ok(key);
            }
            break;
        }
    }
    Err("does not trust this project".into())
}

/// Format the suggested entry using TOML's string escaping for the project path.
pub fn project_trust_entry(key: &Path) -> String {
    let key = toml::Value::String(key.display().to_string());
    format!("[projects.{key}]\ntrust_level = \"trusted\"")
}

#[cfg(test)]
mod tests {
    use super::{project_trust_entry, trusted_project_key};
    use std::path::Path;

    #[test]
    fn suggested_entry_round_trips_a_path_with_toml_quotes() {
        let key = Path::new(r#"some "project""#);
        let entry = project_trust_entry(key);
        assert_eq!(trusted_project_key(&entry, [key]), Ok(key));
    }

    #[test]
    fn parse_failure_only_reports_the_line_number() {
        let text = "# comment\n[projects]\nsecret = invalid";
        assert_eq!(
            trusted_project_key(text, [Path::new("project")]),
            Err("is not valid TOML (line 3)".into()),
        );
    }
}
