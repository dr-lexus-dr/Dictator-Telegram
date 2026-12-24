use super::{read_error_response, AssistantTurn, ChatRequest, LlmClient, Message, ToolCall};
use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde_json::{json, Value};

/// OpenAI-compatible Chat Completions client. Covers OpenAI, OpenRouter,
/// Ollama and most local/self-hosted gateways that speak `/chat/completions`.
pub struct OpenAiClient {
    http: Client,
    base_url: String,
    api_key: Option<String>,
}

impl OpenAiClient {
    pub fn new(http: Client, base_url: impl Into<String>, api_key: Option<String>) -> Self {
        Self {
            http,
            base_url: base_url.into(),
            api_key,
        }
    }
}

#[async_trait]
impl LlmClient for OpenAiClient {
    async fn chat(&self, req: ChatRequest) -> Result<AssistantTurn> {
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));

        let mut messages = Vec::with_capacity(req.messages.len() + 1);
        messages.push(json!({"role": "system", "content": req.system}));
        for message in &req.messages {
            messages.push(message_to_openai(message));
        }

        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.parameters,
                    }
                })
            })
            .collect();

        let mut body = json!({
            "model": req.model,
            "messages": messages,
            "max_tokens": req.max_tokens,
        });
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools);
            body["tool_choice"] = json!("auto");
        }
        if let Some(temperature) = req.temperature {
            body["temperature"] = json!(temperature);
        }

        let builder = self.http.post(&url).json(&body);
        let builder = match &self.api_key {
            Some(key) => builder.bearer_auth(key),
            None => builder,
        };
        let resp = builder
            .send()
            .await
            .with_context(|| format!("request to {url} failed"))?;
        if !resp.status().is_success() {
            return Err(read_error_response("OpenAI-compatible", resp).await);
        }
        let raw = resp
            .text()
            .await
            .context("failed to read OpenAI-compatible response body")?;
        let value: Value =
            serde_json::from_str(&raw).context("invalid JSON from OpenAI-compatible provider")?;
        parse_response(&value)
    }
}

pub(crate) fn message_to_openai(message: &Message) -> Value {
    match message {
        Message::User { content } => json!({"role": "user", "content": content}),
        Message::Assistant {
            content,
            tool_calls,
        } => {
            let content = match content {
                Some(text) => Value::String(text.clone()),
                None => Value::Null,
            };
            let mut obj = json!({"role": "assistant", "content": content});
            if !tool_calls.is_empty() {
                let calls: Vec<Value> = tool_calls
                    .iter()
                    .map(|call| {
                        let arguments = serde_json::to_string(&call.arguments)
                            .unwrap_or_else(|_| "{}".to_string());
                        json!({
                            "id": call.id,
                            "type": "function",
                            "function": {"name": call.name, "arguments": arguments}
                        })
                    })
                    .collect();
                obj["tool_calls"] = Value::Array(calls);
            }
            obj
        }
        Message::Tool {
            tool_call_id,
            name,
            content,
        } => json!({
            "role": "tool",
            "tool_call_id": tool_call_id,
            "name": name,
            "content": content,
        }),
    }
}

pub(crate) fn parse_response(value: &Value) -> Result<AssistantTurn> {
    if let Some(error) = value.get("error") {
        if !error.is_null() {
            bail!("provider returned an error: {error}");
        }
    }
    let choice = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .ok_or_else(|| anyhow!("response has no choices: {value}"))?;
    let message = choice
        .get("message")
        .ok_or_else(|| anyhow!("response choice has no message"))?;

    let text = match message.get("content") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Array(parts)) => {
            let joined = parts
                .iter()
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("");
            Some(joined)
        }
        _ => None,
    }
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty());

    let mut tool_calls = Vec::new();
    if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
        for (idx, call) in calls.iter().enumerate() {
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("call_{idx}"));
            let function = call.get("function").unwrap_or(call);
            let name = function
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let raw_arguments = match function.get("arguments") {
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
                None => "{}".to_string(),
            };
            let arguments = serde_json::from_str::<Value>(&raw_arguments)
                .unwrap_or_else(|_| json!({"_raw_arguments": raw_arguments}));
            if !name.is_empty() {
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
    }

    Ok(AssistantTurn {
        text,
        tool_calls,
        finish_reason: choice
            .get("finish_reason")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_and_tool_calls() {
        let value = json!({
            "choices": [{
                "finish_reason": "tool_calls",
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {"name": "list_dir", "arguments": "{\"path\":\".\"}"}
                    }]
                }
            }]
        });
        let turn = parse_response(&value).unwrap();
        assert!(turn.text.is_none());
        assert_eq!(turn.tool_calls.len(), 1);
        assert_eq!(turn.tool_calls[0].name, "list_dir");
        assert_eq!(turn.tool_calls[0].arguments["path"], ".");
    }

    #[test]
    fn parses_plain_and_array_content() {
        let plain = json!({"choices": [{"message": {"content": "  hi  "}}]});
        assert_eq!(parse_response(&plain).unwrap().text.as_deref(), Some("hi"));
        let parts = json!({
            "choices": [{"message": {"content": [{"type": "text", "text": "a"}, {"type": "text", "text": "b"}]}}]
        });
        assert_eq!(parse_response(&parts).unwrap().text.as_deref(), Some("ab"));
    }

    #[test]
    fn serializes_tool_result_and_missing_args() {
        let m = Message::Tool {
            tool_call_id: "c1".into(),
            name: "x".into(),
            content: "ok".into(),
        };
        assert_eq!(message_to_openai(&m)["role"], "tool");
        let turn = parse_response(&json!({
            "choices": [{"message": {"content": "", "tool_calls": [
                {"id": "1", "function": {"name": "shell", "arguments": "not json"}}
            ]}}]
        }))
        .unwrap();
        assert_eq!(turn.tool_calls[0].arguments["_raw_arguments"], "not json");
        assert!(turn.text.is_none());
    }
}
