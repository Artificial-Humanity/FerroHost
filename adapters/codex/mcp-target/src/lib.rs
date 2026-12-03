//! Codex project MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "codex",
    title: "Codex",
    path: ".codex/config.toml",
    layout: McpProjectLayout::Toml {
        servers_key: "mcp_servers",
    },
};
