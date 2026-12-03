//! Antigravity project MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "antigravity",
    title: "Antigravity",
    path: ".agents/mcp_config.json",
    layout: McpProjectLayout::Json {
        servers_key: "mcpServers",
        default_top: &[],
    },
};
