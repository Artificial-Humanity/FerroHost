//! Native request metadata for Claude Code account quota evidence.

use std::path::{Path, PathBuf};

pub const AUTH_STATUS_ARGS: &[&str] = &["auth", "status", "--json"];

pub fn local_account_path(home: &Path) -> PathBuf {
    home.join(".claude.json")
}

pub fn credentials_path(home: &Path) -> PathBuf {
    home.join(".claude").join(".credentials.json")
}

#[derive(Clone, Copy)]
pub enum OAuthEndpoint {
    Usage,
    Profile,
}

impl OAuthEndpoint {
    /// Render the Claude-specific curl config lines. The caller validates the token
    /// before rendering and supplies the curl transport settings.
    pub fn curl_config_request(self, token: &str) -> String {
        let endpoint = match self {
            Self::Usage => "usage",
            Self::Profile => "profile",
        };
        format!(
            "url = \"https://api.anthropic.com/api/oauth/{endpoint}\"\nheader = \"Accept: application/json\"\nheader = \"anthropic-beta: oauth-2025-04-20\"\nheader = \"User-Agent: claude-code/2.1.312\"\nheader = \"Authorization: Bearer {token}\"\n"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_paths_keep_the_supplied_home_lexical() {
        let home = Path::new("work").join("..").join("fixture");
        let account = ["work", "..", "fixture", ".claude.json"].join(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(
            local_account_path(&home).as_os_str(),
            Path::new(&account).as_os_str()
        );
        assert_eq!(
            credentials_path(Path::new("")),
            Path::new(".claude").join(".credentials.json")
        );
    }
}
