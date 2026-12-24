use super::{read_error_response, AssistantTurn, ChatRequest, LlmClient, Message, ToolCall};
use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Dual-mode OpenAI Codex client:
/// 1. **OpenAI Responses API (`/v1/responses`)** when an API key is configured — supports
///    `gpt-5.3-codex`, `gpt-5.2-codex`, `gpt-5.1-codex`, `gpt-5-codex`, `codex-mini-latest`,
///    and full function-calling tool loops (`function_call` / `function_call_output`).
/// 2. **Local OpenAI Codex CLI (`codex exec`)** when no API key is configured — uses the
///    user's local ChatGPT Plus/Pro OAuth login (`~/.codex/auth.json` via `codex login`)
///    with zero extra API billing!
pub struct CodexClient {
    http: Client,
    base_url: String,
    api_key: Option<String>,
    workspace_dir: PathBuf,
    timeout_secs: u64,
}

impl CodexClient {
    pub fn new(
        http: Client,
        base_url: impl Into<String>,
        api_key: Option<String>,
        workspace_dir: PathBuf,
        timeout_secs: u64,
    ) -> Self {
        Self {
            http,
            base_url: base_url.into(),
            api_key,
            workspace_dir,
            timeout_secs: timeout_secs.max(30),
        }
    }

    async fn chat_responses_api(&self, api_key: &str, req: ChatRequest) -> Result<AssistantTurn> {
        let url = format!("{}/responses", self.base_url.trim_end_matches('/'));
        let body = build_responses_body(&req);

        let resp = self
            .http
            .post(&url)
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .with_context(|| format!("request to OpenAI Codex Responses API ({url}) failed"))?;

        if !resp.status().is_success() {
            return Err(read_error_response("OpenAI Codex", resp).await);
        }

        let raw = resp
            .text()
            .await
            .context("failed to read OpenAI Codex response body")?;
        let value: Value =
            serde_json::from_str(&raw).context("invalid JSON from OpenAI Codex Responses API")?;
        parse_responses_output(&value)
    }

    async fn chat_local_cli(&self, req: ChatRequest) -> Result<AssistantTurn> {
        let prompt = format_messages_for_codex_cli(&req);
        let out_file = std::env::temp_dir().join(format!(
            "dictator-codex-{}.txt",
            uuid::Uuid::new_v4().simple()
        ));

        let mut cmd = codex_command();
        cmd.arg("exec")
            .arg("--skip-git-repo-check")
            .arg("--sandbox")
            .arg("read-only")
            .arg("--output-last-message")
            .arg(&out_file);
        if !req.model.trim().is_empty() {
            cmd.arg("-m").arg(req.model.trim());
        }
        cmd.arg("-")
            .current_dir(&self.workspace_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().context(
            "failed to spawn `codex` CLI — install it (`npm i -g @openai/codex`) and run `codex login`, or set OPENAI_API_KEY",
        )?;

        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(prompt.as_bytes()).await;
            let _ = stdin.shutdown().await;
        }

        let output = match tokio::time::timeout(
            Duration::from_secs(self.timeout_secs),
            child.wait_with_output(),
        )
        .await
        {
            Ok(Ok(out)) => out,
            Ok(Err(err)) => {
                let _ = std::fs::remove_file(&out_file);
                return Err(err).context("failed to wait for `codex` CLI");
            }
            Err(_) => {
                let _ = std::fs::remove_file(&out_file);
                bail!("`codex exec` timed out after {} seconds", self.timeout_secs);
            }
        };

        let last_msg = std::fs::read_to_string(&out_file).ok();
        let _ = std::fs::remove_file(&out_file);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim()
            } else {
                stdout.trim()
            };
            bail!(
                "codex CLI exited with {}: {}",
                output.status,
                crate::text::truncate_bytes(detail, 1500)
            );
        }

        let text = last_msg
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
                (!s.is_empty()).then_some(s)
            })
            .map(|s| s.trim().to_string());

        Ok(AssistantTurn {
            text,
            tool_calls: Vec::new(),
            finish_reason: Some("stop".to_string()),
        })
    }
}

#[async_trait]
impl LlmClient for CodexClient {
    async fn chat(&self, req: ChatRequest) -> Result<AssistantTurn> {
        if let Some(key) = self
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty())
        {
            self.chat_responses_api(key, req).await
        } else {
            self.chat_local_cli(req).await
        }
    }
}

/// Resolves the `codex` executable cleanly on both Linux and Windows (`codex.cmd` via `cmd /C` if needed).
pub fn codex_command() -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "codex"]);
        cmd
    }
    #[cfg(not(windows))]
    {
        Command::new("codex")
    }
}

/// Checks if `codex` CLI is installed and returns its version string if available.
pub fn detect_codex_cli_version() -> Option<String> {
    #[cfg(windows)]
    let out = std::process::Command::new("cmd")
        .args(["/C", "codex", "--version"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    #[cfg(not(windows))]
    let out = std::process::Command::new("codex")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .ok()?;

    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        Some("codex".to_string())
    } else {
        Some(text)
    }
}

/// Checks whether a local Codex OAuth login (`~/.codex/auth.json` or `$CODEX_HOME/auth.json`) exists.
pub fn has_codex_oauth_file() -> bool {
    if let Ok(home) = std::env::var("CODEX_HOME") {
        let p = PathBuf::from(home).join("auth.json");
        if p.is_file() {
            return true;
        }
    }
    dirs::home_dir()
        .map(|h| h.join(".codex").join("auth.json").is_file())
        .unwrap_or(false)
}

/// Returns `true` if `codex` CLI is available on this machine.
pub fn is_codex_cli_available() -> bool {
    detect_codex_cli_version().is_some()
}

pub(crate) fn build_responses_body(req: &ChatRequest) -> Value {
    let mut input: Vec<Value> = Vec::new();
    for message in &req.messages {
        match message {
            Message::User { content } => {
                input.push(json!({
                    "role": "user",
                    "content": content,
                }));
            }
            Message::Assistant {
                content,
                tool_calls,
            } => {
                if let Some(text) = content.as_deref().filter(|t| !t.trim().is_empty()) {
                    input.push(json!({
                        "role": "assistant",
                        "content": text,
                    }));
                }
                for call in tool_calls {
                    let arguments =
                        serde_json::to_string(&call.arguments).unwrap_or_else(|_| "{}".to_string());
                    input.push(json!({
                        "type": "function_call",
                        "call_id": call.id,
                        "name": call.name,
                        "arguments": arguments,
                    }));
                }
            }
            Message::Tool {
                tool_call_id,
                content,
                ..
            } => {
                input.push(json!({
                    "type": "function_call_output",
                    "call_id": tool_call_id,
                    "output": content,
                }));
            }
        }
    }

    let tools: Vec<Value> = req
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.parameters,
            })
        })
        .collect();

    let mut body = json!({
        "model": req.model,
        "instructions": req.system,
        "input": input,
        "max_output_tokens": req.max_tokens,
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools);
        body["tool_choice"] = json!("auto");
    }
    if let Some(temp) = req.temperature {
        // Codex / reasoning models may reject temperature, only send for non-reasoning if set
        if !req.model.starts_with("o3") && !req.model.starts_with("o4") {
            body["temperature"] = json!(temp);
        }
    }
    body
}

pub(crate) fn parse_responses_output(value: &Value) -> Result<AssistantTurn> {
    if let Some(error) = value.get("error") {
        if !error.is_null() {
            bail!("OpenAI Codex returned an error: {error}");
        }
    }

    let mut text_parts: Vec<String> = Vec::new();
    let mut tool_calls: Vec<ToolCall> = Vec::new();

    if let Some(output) = value.get("output").and_then(Value::as_array) {
        for (idx, item) in output.iter().enumerate() {
            match item.get("type").and_then(Value::as_str).unwrap_or("") {
                "message" => {
                    if let Some(content) = item.get("content").and_then(Value::as_array) {
                        for part in content {
                            if let Some(t) = part.get("text").and_then(Value::as_str) {
                                if !t.is_empty() {
                                    text_parts.push(t.to_string());
                                }
                            }
                        }
                    }
                }
                "function_call" => {
                    let id = item
                        .get("call_id")
                        .or_else(|| item.get("id"))
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| format!("codex_call_{idx}"));
                    let name = item
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| anyhow!("Codex function_call missing name: {item}"))?
                        .to_string();
                    let arguments = match item.get("arguments") {
                        Some(Value::String(raw)) => {
                            let raw = raw.trim();
                            if raw.is_empty() {
                                json!({})
                            } else {
                                serde_json::from_str(raw).unwrap_or_else(|_| json!({ "raw": raw }))
                            }
                        }
                        Some(Value::Object(map)) => Value::Object(map.clone()),
                        _ => json!({}),
                    };
                    tool_calls.push(ToolCall {
                        id,
                        name,
                        arguments,
                    });
                }
                _ => {}
            }
        }
    }

    // Also support top-level convenience field `output_text` when `output` is absent/empty
    if text_parts.is_empty() {
        if let Some(ot) = value.get("output_text").and_then(Value::as_str) {
            if !ot.trim().is_empty() {
                text_parts.push(ot.trim().to_string());
            }
        }
    }

    let text = if text_parts.is_empty() {
        None
    } else {
        Some(text_parts.join("\n").trim().to_string())
    };
    let finish_reason = value
        .get("status")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    Ok(AssistantTurn {
        text,
        tool_calls,
        finish_reason,
    })
}

pub(crate) fn format_messages_for_codex_cli(req: &ChatRequest) -> String {
    let mut out = String::new();
    if !req.system.trim().is_empty() {
        out.push_str("System instructions:\n");
        out.push_str(req.system.trim());
        out.push_str("\n\n");
    }
    for msg in &req.messages {
        match msg {
            Message::User { content } => {
                out.push_str("User:\n");
                out.push_str(content);
                out.push_str("\n\n");
            }
            Message::Assistant {
                content: Some(text),
                ..
            } if !text.trim().is_empty() => {
                out.push_str("Assistant:\n");
                out.push_str(text);
                out.push_str("\n\n");
            }
            _ => {}
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::ToolSpec;

    #[test]
    fn builds_responses_api_payload_with_tools_and_outputs() {
        let req = ChatRequest {
            model: "gpt-5.3-codex".to_string(),
            system: "You are Dictator.".to_string(),
            messages: vec![
                Message::User {
                    content: "Read Cargo.toml".to_string(),
                },
                Message::Assistant {
                    content: None,
                    tool_calls: vec![ToolCall {
                        id: "call_1".to_string(),
                        name: "read_file".to_string(),
                        arguments: json!({"path": "Cargo.toml"}),
                    }],
                },
                Message::Tool {
                    tool_call_id: "call_1".to_string(),
                    name: "read_file".to_string(),
                    content: "[workspace]".to_string(),
                },
            ],
            tools: vec![ToolSpec {
                name: "read_file".to_string(),
                description: "Read a file".to_string(),
                parameters: json!({"type": "object"}),
            }],
            max_tokens: 2048,
            temperature: Some(0.2),
        };

        let body = build_responses_body(&req);
        assert_eq!(body["model"], "gpt-5.3-codex");
        assert_eq!(body["instructions"], "You are Dictator.");
        let input = body["input"].as_array().unwrap();
        assert_eq!(input.len(), 3);
        assert_eq!(input[1]["type"], "function_call");
        assert_eq!(input[1]["call_id"], "call_1");
        assert_eq!(input[2]["type"], "function_call_output");
        assert_eq!(input[2]["output"], "[workspace]");
        assert_eq!(body["tools"][0]["name"], "read_file");
    }

    #[test]
    fn parses_responses_api_text_and_function_calls() {
        let payload = json!({
            "status": "completed",
            "output": [
                {
                    "type": "message",
                    "role": "assistant",
                    "content": [
                        {"type": "output_text", "text": "Checking your workspace now."}
                    ]
                },
                {
                    "type": "function_call",
                    "call_id": "fc_42",
                    "name": "list_dir",
                    "arguments": "{\"path\": \".\"}"
                }
            ]
        });

        let turn = parse_responses_output(&payload).unwrap();
        assert_eq!(turn.text.as_deref(), Some("Checking your workspace now."));
        assert_eq!(turn.tool_calls.len(), 1);
        assert_eq!(turn.tool_calls[0].id, "fc_42");
        assert_eq!(turn.tool_calls[0].name, "list_dir");
        assert_eq!(turn.tool_calls[0].arguments["path"], ".");
    }

    #[test]
    fn formats_conversation_for_local_codex_cli() {
        let req = ChatRequest {
            model: "gpt-5.3-codex".to_string(),
            system: "Be concise".to_string(),
            messages: vec![Message::User {
                content: "Explain borrow checker".to_string(),
            }],
            tools: Vec::new(),
            max_tokens: 1024,
            temperature: None,
        };
        let prompt = format_messages_for_codex_cli(&req);
        assert!(prompt.contains("Be concise"));
        assert!(prompt.contains("Explain borrow checker"));
    }
}
