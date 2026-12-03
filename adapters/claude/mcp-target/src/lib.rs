//! Claude Code project MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "claude",
    title: "Claude Code",
    path: ".mcp.json",
    layout: McpProjectLayout::Json {
        servers_key: "mcpServers",
        default_top: &[],
    },
};
