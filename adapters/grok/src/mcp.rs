//! Grok's project MCP server fields in `[mcp_servers.<name>]`.

use ferrohost_contracts::McpServer;
use ferrohost_contracts::{Adapter, Mcp, McpConfig, McpConfigValue, McpEnvValue, McpHeaderValue};
use ferrohost_grok_mcp_target::PROJECT_MCP_TARGET;

#[derive(Debug)]
pub struct GrokMcpAdapter;

impl Adapter for GrokMcpAdapter {
    fn vendor_id(&self) -> &'static str {
        PROJECT_MCP_TARGET.vendor_id
    }
}

impl Mcp for GrokMcpAdapter {
    fn config_targets(&self) -> &'static [&'static str] {
        &[PROJECT_MCP_TARGET.path]
    }

    fn write_config<'a>(&self, server: McpServer<'a>) -> Result<McpConfig<'a>, String> {
        match server {
            McpServer::Stdio { command, args, env } => stdio(command, args, env),
            McpServer::Http { url, headers } => http(url, headers),
            McpServer::Sse { .. } => {
                Err("Grok connects to streamable HTTP servers only, not SSE".into())
            }
        }
    }
}

fn stdio<'a>(
    command: &'a str,
    args: &'a [String],
    env: Vec<(&'a str, McpEnvValue<'a>)>,
) -> Result<McpConfig<'a>, String> {
    use McpConfigValue::{List, Map, Text};

    let mut fields = vec![("command", Text(command))];
    if !args.is_empty() {
        fields.push(("args", List(args.iter().map(String::as_str).collect())));
    }
    let (mut literals, mut forwarded) = (Vec::new(), Vec::new());
    for (key, value) in env {
        match value {
            McpEnvValue::Literal(value) => literals.push((key, value.into())),
            McpEnvValue::Secret(var) if var == key => forwarded.push(var),
            McpEnvValue::Secret(var) => {
                return Err(format!(
                    "`env.{key}` reads the variable `{var}`, and Grok forwards \
                     a secret variable under its own name"
                ));
            }
        }
    }
    if !literals.is_empty() {
        fields.push(("env", Map(literals)));
    }
    if !forwarded.is_empty() {
        fields.push(("env_vars", List(forwarded)));
    }
    Ok(fields)
}

fn http<'a>(
    url: &'a str,
    headers: Vec<(&'a str, McpHeaderValue<'a>)>,
) -> Result<McpConfig<'a>, String> {
    use McpConfigValue::{Map, Text};

    let mut fields = vec![("url", Text(url))];
    let (mut literals, mut from_env, mut bearer) = (Vec::new(), Vec::new(), None);
    for (header, value) in headers {
        match value {
            McpHeaderValue::Literal(value) => literals.push((header, value.into())),
            McpHeaderValue::Secret { env, scheme: None } => from_env.push((header, env.into())),
            McpHeaderValue::Secret {
                env,
                scheme: Some(scheme),
            } if header.eq_ignore_ascii_case("authorization")
                && scheme.eq_ignore_ascii_case("bearer") =>
            {
                bearer = Some(env);
            }
            McpHeaderValue::Secret {
                scheme: Some(scheme),
                ..
            } => {
                return Err(format!(
                    "the secret header `{header}` has the scheme `{scheme}`, and \
                     Grok sends a secret header either whole or as \
                     `Authorization: Bearer`"
                ));
            }
        }
    }
    if let Some(env) = bearer {
        fields.push(("bearer_token_env_var", Text(env)));
    }
    if !literals.is_empty() {
        fields.push(("http_headers", Map(literals)));
    }
    if !from_env.is_empty() {
        fields.push(("env_http_headers", Map(from_env)));
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use McpConfigValue::{List, Map, Text};

    #[test]
    fn stdio_keeps_arguments_and_variables_in_input_order() {
        let args = ["-y".into(), "tools".into()];
        let config = GrokMcpAdapter
            .write_config(McpServer::Stdio {
                command: "npx",
                args: &args,
                env: vec![
                    ("Z_MODE", McpEnvValue::Literal("z")),
                    ("Z_TOKEN", McpEnvValue::Secret("Z_TOKEN")),
                    ("A_MODE", McpEnvValue::Literal("a")),
                    ("A_TOKEN", McpEnvValue::Secret("A_TOKEN")),
                ],
            })
            .unwrap();
        assert_eq!(
            config,
            [
                ("command", Text("npx")),
                ("args", List(vec!["-y", "tools"])),
                (
                    "env",
                    Map(vec![("Z_MODE", "z".into()), ("A_MODE", "a".into())])
                ),
                ("env_vars", List(vec!["Z_TOKEN", "A_TOKEN"])),
            ]
        );
    }

    #[test]
    fn http_keeps_whole_header_and_bearer_secrets_as_variable_names() {
        let config = GrokMcpAdapter
            .write_config(McpServer::Http {
                url: "https://mcp.example.com",
                headers: vec![
                    ("X-Client", McpHeaderValue::Literal("fl")),
                    (
                        "X-Token",
                        McpHeaderValue::Secret {
                            env: "API_TOKEN",
                            scheme: None,
                        },
                    ),
                    (
                        "authorization",
                        McpHeaderValue::Secret {
                            env: "AUTH_TOKEN",
                            scheme: Some("bEaReR"),
                        },
                    ),
                ],
            })
            .unwrap();
        assert_eq!(
            config,
            [
                ("url", Text("https://mcp.example.com")),
                ("bearer_token_env_var", Text("AUTH_TOKEN")),
                ("http_headers", Map(vec![("X-Client", "fl".into())])),
                (
                    "env_http_headers",
                    Map(vec![("X-Token", "API_TOKEN".into())])
                ),
            ]
        );
    }

    #[test]
    fn absent_optional_fields_are_omitted() {
        let config = GrokMcpAdapter
            .write_config(McpServer::Stdio {
                command: "tool",
                args: &[],
                env: vec![],
            })
            .unwrap();
        assert_eq!(config, [("command", Text("tool"))]);
    }

    #[test]
    fn unsupported_secret_and_sse_refusals_keep_their_clauses() {
        let cases = [
            (
                McpServer::Stdio {
                    command: "tool",
                    args: &[],
                    env: vec![("GITHUB_TOKEN", McpEnvValue::Secret("GH_PAT"))],
                },
                "`env.GITHUB_TOKEN` reads the variable `GH_PAT`, and Grok forwards a secret variable under its own name",
            ),
            (
                McpServer::Sse {
                    url: "https://mcp.example.com",
                    headers: vec![],
                },
                "Grok connects to streamable HTTP servers only, not SSE",
            ),
            (
                McpServer::Http {
                    url: "https://mcp.example.com",
                    headers: vec![(
                        "Authorization",
                        McpHeaderValue::Secret {
                            env: "AUTH_TOKEN",
                            scheme: Some("Basic"),
                        },
                    )],
                },
                "the secret header `Authorization` has the scheme `Basic`, and Grok sends a secret header either whole or as `Authorization: Bearer`",
            ),
        ];
        for (server, reason) in cases {
            assert_eq!(GrokMcpAdapter.write_config(server).unwrap_err(), reason);
        }
    }
}
