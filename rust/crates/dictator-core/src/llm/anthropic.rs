use super::{read_error_response, AssistantTurn, ChatRequest, LlmClient, Message, ToolCall};
use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};

/// Native Anthropic Messages API client (`/messages`).
pub struct AnthropicClient {
    http: Client,
    base_url: String,
    api_key: Option<String>,
}

impl AnthropicClient {
    pub fn new(http: Client, base_url: impl Into<String>, api_key: Option<String>) -> Self {
        Self {
            http,
            base_url: base_url.into(),
            api_key,
        }
    }
}

#[async_trait]
impl LlmClient for AnthropicClient {
    async fn chat(&self, req: ChatRequest) -> Result<AssistantTurn> {
        let url = format!("{}/messages", self.base_url.trim_end_matches('/'));
        let messages = build_messages(&req.messages);
        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.parameters,
                })
            })
            .collect();

        let mut body = json!({
            "model": req.model,
            "max_tokens": req.max_tokens,
            "system": req.system,
            "messages": messages,
        });
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools);
        }
        if let Some(temperature) = req.temperature {
            body["temperature"] = json!(temperature);
        }

        let builder = self
            .http
            .post(&url)
            .header("anthropic-version", "2023-06-01")
            .json(&body);
        let builder = match &self.api_key {
            Some(key) => builder.header("x-api-key", key),
            None => builder,
        };
        let resp = builder
            .send()
            .await
            .with_context(|| format!("request to {url} failed"))?;
        if !resp.status().is_success() {
            return Err(read_error_response("Anthropic", resp).await);
        }
        let raw = resp
            .text()
            .await
            .context("failed to read Anthropic response body")?;
        let value: Value = serde_json::from_str(&raw).context("invalid JSON from Anthropic")?;
        parse_response(&value)
    }
}

pub(crate) fn build_messages(messages: &[Message]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();

    for message in messages {
        let (role, mut blocks) = match message {
            Message::User { content } => ("user", vec![json!({"type": "text", "text": content})]),
            Message::Assistant {
                content,
                tool_calls,
            } => {
                let mut blocks = Vec::new();
                if let Some(text) = content {
                    if !text.is_empty() {
                        blocks.push(json!({"type": "text", "text": text}));
                    }
                }
                for call in tool_calls {
                    blocks.push(json!({
                        "type": "tool_use",
                        "id": call.id,
                        "name": call.name,
                        "input": call.arguments,
                    }));
                }
                ("assistant", blocks)
            }
            Message::Tool {
                tool_call_id,
                content,
                ..
            } => (
                "user",
                vec![json!({
                    "type": "tool_result",
                    "tool_use_id": tool_call_id,
                    "content": content,
                })],
            ),
        };

        if let Some(last) = out.last_mut() {
            if last.get("role").and_then(Value::as_str) == Some(role) {
                if let Some(existing) = last.get_mut("content").and_then(Value::as_array_mut) {
                    existing.append(&mut blocks);
                    continue;
                }
            }
        }
        if blocks.is_empty() {
            continue;
        }
        out.push(json!({"role": role, "content": blocks}));
    }

    out
}

pub(crate) fn parse_response(value: &Value) -> Result<AssistantTurn> {
    if value.get("type").and_then(Value::as_str) == Some("error") {
        bail!("Anthropic returned an error: {value}");
    }
    let blocks = value
        .get("content")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("response has no content array: {value}"))?;

    let mut text_parts = Vec::new();
    let mut tool_calls = Vec::new();
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(text) = block.get("text").and_then(Value::as_str) {
                    text_parts.push(text.to_string());
                }
            }
            Some("tool_use") => {
                let id = block
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or("tool_call")
                    .to_string();
                let name = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let arguments = block.get("input").cloned().unwrap_or_else(|| json!({}));
                if !name.is_empty() {
                    tool_calls.push(ToolCall {
                        id,
                        name,
                        arguments,
                    });
                }
            }
            _ => {}
        }
    }
    let joined = text_parts.join("");
    let text = Some(joined.trim().to_string()).filter(|s| !s.is_empty());

    Ok(AssistantTurn {
        text,
        tool_calls,
        finish_reason: value
            .get("stop_reason")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_tool_results_into_one_user_turn() {
        let messages = vec![
            Message::User {
                content: "list files".into(),
            },
            Message::Assistant {
                content: Some("checking".into()),
                tool_calls: vec![
                    ToolCall {
                        id: "t1".into(),
                        name: "list_dir".into(),
                        arguments: json!({"path": "."}),
                    },
                    ToolCall {
                        id: "t2".into(),
                        name: "read_file".into(),
                        arguments: json!({"path": "a.txt"}),
                    },
                ],
            },
            Message::Tool {
                tool_call_id: "t1".into(),
                name: "list_dir".into(),
                content: "a.txt".into(),
            },
            Message::Tool {
                tool_call_id: "t2".into(),
                name: "read_file".into(),
                content: "hello".into(),
            },
            Message::User {
                content: "now summarize".into(),
            },
        ];
        let built = build_messages(&messages);
        assert_eq!(built.len(), 3);
        assert_eq!(built[2]["role"], "user");
        let blocks = built[2]["content"].as_array().unwrap();
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0]["type"], "tool_result");
        assert_eq!(blocks[1]["type"], "tool_result");
        assert_eq!(blocks[2]["type"], "text");
    }

    #[test]
    fn parses_text_and_tool_use() {
        let value = json!({
            "content": [
                {"type": "text", "text": "Let me check. "},
                {"type": "tool_use", "id": "tu_1", "name": "list_dir", "input": {"path": "."}}
            ],
            "stop_reason": "tool_use"
        });
        let turn = parse_response(&value).unwrap();
        assert_eq!(turn.text.as_deref(), Some("Let me check."));
        assert_eq!(turn.tool_calls.len(), 1);
        assert_eq!(turn.tool_calls[0].name, "list_dir");
        assert_eq!(turn.tool_calls[0].id, "tu_1");
        assert!(turn.has_tool_calls());
    }
}
