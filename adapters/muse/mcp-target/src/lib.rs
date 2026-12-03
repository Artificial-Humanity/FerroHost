//! Muse project MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "muse",
    title: "Muse",
    path: ".muse/settings.json",
    layout: McpProjectLayout::Json {
        servers_key: "mcp_servers",
        default_top: &[("schema_version", "1")],
    },
};
