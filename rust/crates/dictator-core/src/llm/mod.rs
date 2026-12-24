pub mod anthropic;
pub mod codex;
pub mod openai;

use crate::config::{Config, Provider};
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "role", rename_all = "lowercase")]
pub enum Message {
    User {
        content: String,
    },
    Assistant {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tool_calls: Vec<ToolCall>,
    },
    Tool {
        tool_call_id: String,
        name: String,
        content: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub max_tokens: u32,
    pub temperature: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct AssistantTurn {
    pub text: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub finish_reason: Option<String>,
}

impl AssistantTurn {
    pub fn has_tool_calls(&self) -> bool {
        !self.tool_calls.is_empty()
    }
}

#[async_trait]
pub trait LlmClient: Send + Sync {
    async fn chat(&self, req: ChatRequest) -> Result<AssistantTurn>;
}

/// Build an HTTP client and the provider adapter selected by the config.
pub fn create_llm(config: &Config) -> Result<Arc<dyn LlmClient>> {
    let base = config.resolved_base_url();
    let key = config.resolved_api_key();
    if config.provider != Provider::Ollama && config.provider != Provider::Codex && key.is_none() {
        let hint = config
            .api_key_env_name()
            .map(|name| format!(" Set {name} or put api_key into config."))
            .unwrap_or_default();
        bail!(
            "API key for provider '{}' is not set.{hint}",
            config.provider.as_str()
        );
    }
    if config.provider == Provider::Codex && key.is_none() && !codex::is_codex_cli_available() {
        bail!(
            "OpenAI Codex requires either OPENAI_API_KEY (for Responses API) or the local `codex` CLI (`npm i -g @openai/codex && codex login`)."
        );
    }

    let timeout = Duration::from_secs(config.agent.request_timeout_secs.max(5));
    let http = reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(20))
        .user_agent(concat!("dictator-rs/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("failed to build HTTP client")?;

    Ok(match config.provider {
        Provider::Anthropic => Arc::new(anthropic::AnthropicClient::new(http, base, key)),
        Provider::Codex => Arc::new(codex::CodexClient::new(
            http,
            base,
            key,
            config.tools.resolved_workspace_dir(),
            config.agent.request_timeout_secs.max(120),
        )),
        Provider::Openai | Provider::Openrouter | Provider::Ollama => {
            Arc::new(openai::OpenAiClient::new(http, base, key))
        }
    })
}

/// Turn a non-2xx provider response into an error with a bounded body excerpt.
pub(crate) async fn read_error_response(provider: &str, resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    anyhow::anyhow!(
        "{provider} API error (HTTP {status}): {}",
        crate::text::truncate_bytes(body.trim(), 2000)
    )
}
