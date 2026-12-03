//! Codex's implementation of FerroHost adapter contracts.

mod catalog;
mod doctor;
mod hosted_launch;
mod mcp;

pub use catalog::CodexCatalogAdapter;
pub use doctor::CodexVersionAdapter;
pub use ferrohost_codex_terminal::{CODEX_BINARY, CODEX_BINARY_ENV_VAR};
pub use hosted_launch::{build_hosted_argv, resolve_hosted_binary, validate_hosted_config};
pub use mcp::CodexMcpAdapter;
