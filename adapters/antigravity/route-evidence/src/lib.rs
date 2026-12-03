//! Native Antigravity route, transcript, and quota request facts.

use std::path::{Path, PathBuf};

/// Canonical vendor name used in native hosted fallback session names.
pub const VENDOR_ID: &str = "antigravity";

const LEGACY_NAME: &str = "agy";

/// Environment marker set by the Antigravity harness.
pub const AGENT_ENV: &str = "ANTIGRAVITY_AGENT";

/// Conversation ID exported to an Antigravity session's subprocesses.
pub const CONVERSATION_ID_ENV: &str = "ANTIGRAVITY_CONVERSATION_ID";

/// Native language-server address.
pub const LS_ADDRESS_ENV: &str = "ANTIGRAVITY_LS_ADDRESS";

/// Native language-server CSRF token.
pub const CSRF_TOKEN_ENV: &str = "ANTIGRAVITY_CSRF_TOKEN";

/// Native agent API executable path.
pub const AGENTAPI_EXE_ENV: &str = "ANTIGRAVITY_AGENTAPI_EXE";

/// Native route values observed in one process environment. The caller supplies
/// the checks for whether an address or executable can be used.
#[derive(Default)]
pub struct ProcessRouteEvidence<'a> {
    pub csrf_token: Option<&'a str>,
    pub ls_address: Option<&'a str>,
    pub agentapi_exe: Option<&'a Path>,
}

/// Read the first usable value of each route variable from a NUL-separated environment.
pub fn process_route_evidence(
    env: &[u8],
    mut address_is_usable: impl FnMut(&str) -> bool,
    mut executable_is_usable: impl FnMut(&Path) -> bool,
) -> ProcessRouteEvidence<'_> {
    let mut evidence = ProcessRouteEvidence::default();
    for entry in env.split(|&byte| byte == 0) {
        let Ok(entry) = std::str::from_utf8(entry) else {
            continue;
        };
        let Some((name, value)) = entry.split_once('=') else {
            continue;
        };
        match name {
            CSRF_TOKEN_ENV if evidence.csrf_token.is_none() && !value.trim().is_empty() => {
                evidence.csrf_token = Some(value);
            }
            LS_ADDRESS_ENV
                if evidence.ls_address.is_none()
                    && !value.trim().is_empty()
                    && address_is_usable(value) =>
            {
                evidence.ls_address = Some(value);
            }
            AGENTAPI_EXE_ENV if evidence.agentapi_exe.is_none() => {
                let executable = Path::new(value);
                if executable_is_usable(executable) {
                    evidence.agentapi_exe = Some(executable);
                }
            }
            _ => {}
        }
    }
    evidence
}

/// Native language-server procedures used to read account quota.
pub enum QuotaRpc {
    Summary,
    UserStatus,
}

impl QuotaRpc {
    /// Returns the procedure name and body expected by the language server.
    pub const fn request(self) -> (&'static str, &'static str) {
        let method = match self {
            Self::Summary => "RetrieveUserQuotaSummary",
            Self::UserStatus => "GetUserStatus",
        };
        (method, "{}")
    }
}

/// Read a legacy persona hint from the native conversation ID.
pub fn host_fallback_persona_hint(conversation_id: &str) -> Option<&str> {
    let conversation_id = conversation_id.trim();
    let matches_vendor =
        |part: &str| part.eq_ignore_ascii_case(VENDOR_ID) || part.eq_ignore_ascii_case(LEGACY_NAME);
    if let Some((first, second)) = conversation_id.split_once(['.', ':']) {
        if matches_vendor(second) {
            return Some(first);
        }
        return matches_vendor(first).then_some(second);
    }
    conversation_id.strip_prefix(LEGACY_NAME)?.strip_prefix('-')
}

/// Return the default brain directory with its legacy lexical spelling.
pub fn brain_root(home: &Path) -> PathBuf {
    home.join(".gemini/antigravity-cli/brain")
}

pub use brain_root as usage_transcript_root;

/// A compact Usage transcript has an exact basename at any depth below the brain.
/// Its ID is the first component under the root, even for a file directly there.
pub fn usage_compact_transcript_session_id<'a>(root: &Path, path: &'a Path) -> Option<&'a str> {
    if path.file_name()?.to_str()? != "transcript.jsonl" {
        return None;
    }
    path.strip_prefix(root)
        .ok()?
        .components()
        .next()?
        .as_os_str()
        .to_str()
}

/// Build the compact transcript path from the raw conversation ID.
pub fn compact_transcript_path(home: &Path, conversation_id: &str) -> PathBuf {
    // Keep the component-wise joins so the reported path uses native separators.
    home.join(".gemini")
        .join("antigravity-cli")
        .join("brain")
        .join(conversation_id)
        .join(".system_generated")
        .join("logs")
        .join("transcript.jsonl")
}

pub use compact_transcript_path as host_fallback_transcript_path;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_route_evidence_keeps_the_first_usable_raw_values() {
        let mut addresses = Vec::new();
        let mut executables = Vec::new();
        let evidence = process_route_evidence(
            b"UNRELATED=ignore\0ANTIGRAVITY_CSRF_TOKEN= \0ANTIGRAVITY_CSRF_TOKEN=\xff\0\
              ANTIGRAVITY_LS_ADDRESS= \0ANTIGRAVITY_LS_ADDRESS=old\0ANTIGRAVITY_LS_ADDRESS= live \0\
              ANTIGRAVITY_LS_ADDRESS=later\0ANTIGRAVITY_CSRF_TOKEN= token=value \0\
              ANTIGRAVITY_CSRF_TOKEN=later\0ANTIGRAVITY_AGENTAPI_EXE=old\0\
              ANTIGRAVITY_AGENTAPI_EXE= path=value \0ANTIGRAVITY_AGENTAPI_EXE=later",
            |address| {
                addresses.push(address.to_owned());
                address == " live "
            },
            |executable| {
                executables.push(executable.to_owned());
                executable == Path::new(" path=value ")
            },
        );
        assert_eq!(evidence.csrf_token, Some(" token=value "));
        assert_eq!(evidence.ls_address, Some(" live "));
        assert_eq!(evidence.agentapi_exe, Some(Path::new(" path=value ")));
        assert_eq!(addresses, ["old", " live "]);
        assert_eq!(
            executables,
            [PathBuf::from("old"), PathBuf::from(" path=value ")]
        );
    }

    #[test]
    fn brain_root_keeps_legacy_separator_spelling() {
        let expected = if cfg!(windows) {
            r"custom-home\.gemini/antigravity-cli/brain"
        } else {
            "custom-home/.gemini/antigravity-cli/brain"
        };
        assert_eq!(
            brain_root(Path::new("custom-home")).as_os_str(),
            std::ffi::OsStr::new(expected)
        );
    }

    #[test]
    fn usage_compact_transcript_uses_exact_basename_and_first_component() {
        let root = Path::new("brain");
        for (path, id) in [
            (
                "brain/ raw id /unusual/logs/transcript.jsonl",
                Some(" raw id "),
            ),
            ("brain/transcript.jsonl", Some("transcript.jsonl")),
            ("brain/session/transcript_full.jsonl", None),
            ("brain/session/Transcript.jsonl", None),
            ("other/session/transcript.jsonl", None),
        ] {
            assert_eq!(
                usage_compact_transcript_session_id(root, Path::new(path)),
                id
            );
        }
    }

    #[test]
    fn hosted_fallback_persona_hints_preserve_legacy_spelling_and_precedence() {
        for (conversation_id, expected) in [
            (" Feira.AgY ", Some("Feira")),
            ("ANTIGRAVITY:Feira", Some("Feira")),
            ("agy:antigravity", Some("agy")),
            ("agy:Feira.other", Some("Feira.other")),
            ("agy-Feira:antigravity", Some("agy-Feira")),
            ("Feira .agy", Some("Feira ")),
            ("Feira. agy", None),
            ("agy:", Some("")),
            (":agy", Some("")),
            (" agy-Feira ", Some("Feira")),
            ("AGY-Feira", None),
            ("agy-Feira.other", None),
            ("unqualified", None),
        ] {
            assert_eq!(host_fallback_persona_hint(conversation_id), expected);
        }
    }

    #[test]
    fn hosted_fallback_transcript_path_keeps_the_raw_conversation_id() {
        let expected = if cfg!(windows) {
            r"custom-home\.gemini\antigravity-cli\brain\ trace-identity \.system_generated\logs\transcript.jsonl"
        } else {
            "custom-home/.gemini/antigravity-cli/brain/ trace-identity /.system_generated/logs/transcript.jsonl"
        };
        assert_eq!(
            host_fallback_transcript_path(Path::new("custom-home"), " trace-identity ").as_os_str(),
            std::ffi::OsStr::new(expected)
        );
    }
}
