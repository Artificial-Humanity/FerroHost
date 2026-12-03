//! Antigravity's project MCP fields in `mcpServers` in `.agents/mcp_config.json`.
//! Stdio servers inherit Antigravity's environment and remote headers are literal.

use ferrohost_antigravity_mcp_target::PROJECT_MCP_TARGET;
use ferrohost_contracts::{
    Adapter, Mcp, McpConfig, McpConfigValue, McpEnvValue, McpHeaderValue, McpServer,
};

#[derive(Debug)]
pub struct AntigravityMcpAdapter;

impl Adapter for AntigravityMcpAdapter {
    fn vendor_id(&self) -> &'static str {
        PROJECT_MCP_TARGET.vendor_id
    }
}

impl Mcp for AntigravityMcpAdapter {
    fn config_targets(&self) -> &'static [&'static str] {
        &[PROJECT_MCP_TARGET.path]
    }

    fn write_config<'a>(&self, server: McpServer<'a>) -> Result<McpConfig<'a>, String> {
        use McpConfigValue::{List, Map, Text};

        match server {
            McpServer::Stdio { command, args, env } => {
                let mut fields = vec![("command", Text(command))];
                if !args.is_empty() {
                    fields.push(("args", List(args.iter().map(String::as_str).collect())));
                }
                let mut literals = Vec::new();
                for (key, value) in env {
                    match value {
                        McpEnvValue::Literal(value) => literals.push((key, value.into())),
                        McpEnvValue::Secret(var) if var == key => {}
                        McpEnvValue::Secret(var) => {
                            return Err(format!(
                                "`env.{key}` reads the variable `{var}`, but a stdio server \
                                 inherits Antigravity's environment, so a secret cannot be \
                                 read under another name"
                            ));
                        }
                    }
                }
                if !literals.is_empty() {
                    fields.push(("env", Map(literals)));
                }
                Ok(fields)
            }
            McpServer::Http { url, headers } => {
                let mut fields = vec![("serverUrl", Text(url))];
                let mut literals = Vec::new();
                for (header, value) in headers {
                    match value {
                        McpHeaderValue::Literal(value) => literals.push((header, value.into())),
                        McpHeaderValue::Secret { .. } => {
                            return Err(format!(
                                "the header `{header}` is a secret, and Antigravity expands no \
                                 `${{…}}` in a header, so a secret header cannot reach the server"
                            ));
                        }
                    }
                }
                if !literals.is_empty() {
                    fields.push(("headers", Map(literals)));
                }
                Ok(fields)
            }
            McpServer::Sse { .. } => Err(
                "Antigravity does not support the legacy SSE transport; only a streamable \
                 HTTP endpoint or a stdio server"
                    .into(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use McpConfigValue::{List, Map, Text};

    #[test]
    fn stdio_keeps_literal_order_and_inherits_same_name_secrets() {
        let adapter = AntigravityMcpAdapter;
        assert_eq!(adapter.vendor_id(), "antigravity");
        assert_eq!(adapter.config_targets(), [".agents/mcp_config.json"]);
        let args = ["-y".into(), "tool".into()];
        let config = adapter
            .write_config(McpServer::Stdio {
                command: "npx",
                args: &args,
                env: vec![
                    ("Z_MODE", McpEnvValue::Literal("debug")),
                    ("TOKEN", McpEnvValue::Secret("TOKEN")),
                    ("A_MODE", McpEnvValue::Literal("compact")),
                ],
            })
            .unwrap();
        assert_eq!(
            config,
            [
                ("command", Text("npx")),
                ("args", List(vec!["-y", "tool"])),
                (
                    "env",
                    Map(vec![
                        ("Z_MODE", "debug".into()),
                        ("A_MODE", "compact".into())
                    ])
                ),
            ]
        );
    }

    #[test]
    fn http_refuses_secret_headers_without_rendering_a_reference() {
        let error = AntigravityMcpAdapter
            .write_config(McpServer::Http {
                url: "https://mcp.example.com",
                headers: vec![(
                    "Authorization",
                    McpHeaderValue::Secret {
                        env: "TOKEN",
                        scheme: Some("Bearer"),
                    },
                )],
            })
            .unwrap_err();
        assert_eq!(
            error,
            "the header `Authorization` is a secret, and Antigravity expands no \
             `${…}` in a header, so a secret header cannot reach the server"
        );
    }
}
