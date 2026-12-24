use crate::config::McpConfig;
use crate::llm::ToolSpec;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;
use tracing::{debug, warn};

/// A single persistent MCP server speaking newline-delimited JSON-RPC over stdio.
struct StdioClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    timeout: Duration,
}

impl StdioClient {
    async fn spawn(
        command: &str,
        args: &[String],
        env: &BTreeMap<String, String>,
        timeout: Duration,
    ) -> Result<Self> {
        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);
        for (key, value) in env {
            cmd.env(key, value);
        }
        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to start MCP server command `{command}`"))?;
        let stdin = child.stdin.take().context("MCP server has no stdin")?;
        let stdout = child.stdout.take().context("MCP server has no stdout")?;
        Ok(Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            timeout,
        })
    }

    async fn send(&mut self, method: &str, params: Option<Value>) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let mut request = json!({"jsonrpc": "2.0", "id": id, "method": method});
        if let Some(params) = params {
            request["params"] = params;
        }
        let line = serde_json::to_string(&request)?;
        self.stdin
            .write_all(line.as_bytes())
            .await
            .context("failed to write MCP request")?;
        self.stdin
            .write_all(b"\n")
            .await
            .context("failed to write MCP request newline")?;
        self.stdin
            .flush()
            .await
            .context("failed to flush MCP request")?;

        let read = async {
            let mut buf = String::new();
            loop {
                buf.clear();
                let n = self
                    .stdout
                    .read_line(&mut buf)
                    .await
                    .context("failed to read MCP response")?;
                if n == 0 {
                    bail!("MCP server closed stdout");
                }
                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let value: Value = serde_json::from_str(trimmed).with_context(|| {
                    format!(
                        "MCP server emitted invalid JSON: {}",
                        crate::text::truncate_bytes(trimmed, 300)
                    )
                })?;
                if value.get("id").and_then(Value::as_u64) != Some(id) {
                    // Ignore notifications and unrelated responses.
                    continue;
                }
                if let Some(error) = value.get("error") {
                    let message = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown MCP error");
                    let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
                    bail!("MCP error {code}: {message}");
                }
                return Ok(value.get("result").cloned().unwrap_or(Value::Null));
            }
        };
        tokio::time::timeout(self.timeout, read)
            .await
            .map_err(|_| anyhow!("MCP request `{method}` timed out after {:?}", self.timeout))?
    }

    async fn notify(&mut self, method: &str, params: Option<Value>) -> Result<()> {
        let mut notification = json!({"jsonrpc": "2.0", "method": method});
        if let Some(params) = params {
            notification["params"] = params;
        }
        let line = serde_json::to_string(&notification)?;
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.write_all(b"\n").await?;
        self.stdin.flush().await?;
        Ok(())
    }

    fn is_alive(&mut self) -> bool {
        self.child.try_wait().ok().flatten().is_none()
    }
}

#[derive(Clone)]
pub struct McpBinding {
    pub server: String,
    pub tool: String,
    pub spec: ToolSpec,
}

pub struct McpManager {
    servers: BTreeMap<String, Arc<Mutex<StdioClient>>>,
    bindings: BTreeMap<String, McpBinding>,
}

impl McpManager {
    pub async fn start(config: &McpConfig) -> Arc<Self> {
        let mut servers = BTreeMap::new();
        let mut bindings = BTreeMap::new();
        if !config.enabled {
            debug!("MCP is disabled");
            return Arc::new(Self { servers, bindings });
        }
        for server in &config.servers {
            if !server.enabled {
                continue;
            }
            let name = sanitize_component(&server.name);
            if name.is_empty() {
                warn!("skipping MCP server with empty/invalid name");
                continue;
            }
            if servers.contains_key(&name) {
                warn!("skipping duplicate MCP server `{name}`");
                continue;
            }
            let timeout = Duration::from_secs(server.timeout_secs.max(1));
            match Self::connect_server(&name, server, timeout, &mut bindings).await {
                Ok(client) => {
                    servers.insert(name.clone(), Arc::new(Mutex::new(client)));
                }
                Err(err) => warn!("MCP server `{name}` failed to start: {err:#}"),
            }
        }
        Arc::new(Self { servers, bindings })
    }

    async fn connect_server(
        name: &str,
        server: &crate::config::McpServerConfig,
        timeout: Duration,
        bindings: &mut BTreeMap<String, McpBinding>,
    ) -> Result<StdioClient> {
        let mut client =
            StdioClient::spawn(&server.command, &server.args, &server.env, timeout).await?;
        let init = json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "dictator",
                "version": env!("CARGO_PKG_VERSION"),
            }
        });
        let result = client.send("initialize", Some(init)).await?;
        debug!(server = name, protocol = ?result.get("protocolVersion"), "MCP initialized");
        client.notify("notifications/initialized", None).await?;

        let mut cursor: Option<String> = None;
        for _ in 0..20 {
            let params = match &cursor {
                Some(cursor) => json!({"cursor": cursor}),
                None => json!({}),
            };
            let result = client.send("tools/list", Some(params)).await?;
            if let Some(tools) = result.get("tools").and_then(Value::as_array) {
                for tool in tools {
                    let Some(original) = tool.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    let original = original.trim().to_string();
                    if original.is_empty() {
                        continue;
                    }
                    let exposed = exposed_name(name, &original);
                    let description = tool
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or("MCP tool")
                        .to_string();
                    let parameters = tool
                        .get("inputSchema")
                        .cloned()
                        .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
                    if bindings.contains_key(&exposed) {
                        warn!(tool = %exposed, "skipping duplicate MCP tool name");
                        continue;
                    }
                    bindings.insert(
                        exposed.clone(),
                        McpBinding {
                            server: name.to_string(),
                            tool: original,
                            spec: ToolSpec {
                                name: exposed,
                                description: format!("[MCP {name}] {description}"),
                                parameters,
                            },
                        },
                    );
                }
            }
            cursor = result
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        Ok(client)
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.bindings
            .values()
            .map(|binding| binding.spec.clone())
            .collect()
    }

    pub fn empty() -> Arc<Self> {
        Arc::new(Self {
            servers: BTreeMap::new(),
            bindings: BTreeMap::new(),
        })
    }

    pub async fn call(&self, exposed: &str, arguments: Value) -> Result<String> {
        let binding = self
            .bindings
            .get(exposed)
            .with_context(|| format!("unknown MCP tool `{exposed}`"))?;
        let server = self
            .servers
            .get(&binding.server)
            .with_context(|| format!("MCP server `{}` is not running", binding.server))?;
        let mut client = server.lock().await;
        if !client.is_alive() {
            bail!("MCP server `{}` is not running", binding.server);
        }
        let result = client
            .send(
                "tools/call",
                Some(json!({"name": binding.tool, "arguments": arguments})),
            )
            .await?;
        Ok(format_tool_result(&result))
    }
}

fn format_tool_result(result: &Value) -> String {
    let is_error = result
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut parts = Vec::new();
    if let Some(items) = result.get("content").and_then(Value::as_array) {
        for item in items {
            match item.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) = item.get("text").and_then(Value::as_str) {
                        parts.push(text.to_string());
                    }
                }
                Some(kind) => {
                    parts.push(format!(
                        "[{kind} content] {}",
                        crate::text::truncate_bytes(&item.to_string(), 1000)
                    ));
                }
                None => parts.push(item.to_string()),
            }
        }
    }
    if parts.is_empty() {
        if let Some(structured) = result.get("structuredContent") {
            parts.push(serde_json::to_string_pretty(structured).unwrap_or_default());
        } else {
            parts.push(result.to_string());
        }
    }
    let mut text = parts.join("\n");
    if is_error {
        text = format!("Error: {text}");
    }
    text
}

fn sanitize_component(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    cleaned.trim_matches('_').to_string()
}

fn exposed_name(server: &str, tool: &str) -> String {
    let server = sanitize_component(server);
    let tool = sanitize_component(tool);
    let prefix = format!("mcp__{server}__");
    let budget = 64usize.saturating_sub(prefix.len()).max(8);
    let mut tool_part: String = tool
        .chars()
        .take(budget.min(tool.chars().count()))
        .collect();
    if tool_part.is_empty() {
        tool_part.push_str("tool");
    }
    format!("{prefix}{tool_part}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposed_names_are_sanitized_and_bounded() {
        let name = exposed_name(
            "My Server!",
            "Very/Long Tool Name With Spaces And More Text",
        );
        assert!(name.starts_with("mcp__my_server__"));
        assert!(name.len() <= 64);
        assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    }

    #[test]
    fn formats_text_and_error_results() {
        let result = json!({"content": [{"type": "text", "text": "hello"}], "isError": true});
        assert_eq!(format_tool_result(&result), "Error: hello");
    }
}
