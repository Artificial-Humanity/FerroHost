//! Muse MCP file metadata.

use ferrohost_contracts::{McpProjectLayout, McpProjectTarget};

/// Default user MCP file, relative to the caller's selected home.
pub const DEFAULT_HOME_MCP_PATH: &str = ".config/muse/settings.json";

pub const PROJECT_MCP_TARGET: McpProjectTarget = McpProjectTarget {
    vendor_id: "muse",
    title: "Muse",
    path: ".muse/settings.json",
    layout: McpProjectLayout::Json {
        servers_key: "mcp_servers",
        default_top: &[("schema_version", "1")],
    },
};
