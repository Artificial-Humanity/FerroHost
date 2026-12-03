//! Claude Code MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

/// Default user MCP file, relative to the caller's selected home.
pub const DEFAULT_HOME_MCP_PATH: &str = ".claude.json";

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "claude",
    title: "Claude Code",
    path: ".mcp.json",
    layout: McpProjectLayout::Json {
        servers_key: "mcpServers",
        default_top: &[],
    },
};
