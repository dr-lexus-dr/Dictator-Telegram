use crate::config::{Config, Provider};
use crate::llm::{create_llm, ChatRequest, LlmClient, Message};
use crate::runtime::Runtime;
use crate::security::{ApprovalOutcome, ApprovalRequest, Approver, Decision, DenyAll};
use crate::text::truncate_bytes;
use crate::tools::ToolRegistry;
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::future::Future;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tracing::{debug, warn};

/// Default instruction used when `system_prompt` is not configured.
pub const DEFAULT_SYSTEM_PROMPT: &str = "\
You are Dictator, a personal AI assistant running on the user's machine. \
Reply in the user's language and be concise and practical. \
When a request needs files or local state, use the available tools instead of guessing. \
Never invent file contents or command output. \
If a tool returns an error, explain the problem or try a corrected approach. \
If a tool is disabled or you cannot do something, say so plainly.";

#[derive(Debug, Clone)]
pub enum AgentEvent {
    ToolStarted {
        tool: String,
        arguments: Value,
    },
    ToolApproval {
        tool: String,
        arguments: Value,
        reason: String,
    },
    ToolFinished {
        tool: String,
        ok: bool,
        output: String,
    },
}

#[async_trait]
pub trait EventSink: Send + Sync {
    async fn emit(&self, event: AgentEvent);
}

/// Event sink that drops all events.
pub struct NoopEvents;

#[async_trait]
impl EventSink for NoopEvents {
    async fn emit(&self, _event: AgentEvent) {}
}

/// Per-turn execution context: approval handling, progress events,
/// cancellation and sub-agent recursion state.
pub struct TurnContext {
    pub approver: Arc<dyn Approver>,
    pub events: Arc<dyn EventSink>,
    pub cancel: Option<CancellationToken>,
    pub depth: u8,
    pub session: Option<String>,
    pub caller_session: Option<String>,
}

impl Default for TurnContext {
    fn default() -> Self {
        Self {
            approver: Arc::new(DenyAll),
            events: Arc::new(NoopEvents),
            cancel: None,
            depth: 0,
            session: None,
            caller_session: None,
        }
    }
}

impl TurnContext {
    pub fn new(approver: Arc<dyn Approver>) -> Self {
        Self {
            approver,
            ..Self::default()
        }
    }

    pub fn with_events(mut self, events: Arc<dyn EventSink>) -> Self {
        self.events = events;
        self
    }

    pub fn with_cancel(mut self, cancel: CancellationToken) -> Self {
        self.cancel = Some(cancel);
        self
    }

    pub fn with_session(mut self, session: impl Into<String>) -> Self {
        self.session = Some(session.into());
        self
    }
}

/// Tool-using conversational agent. The agent is independent of any transport;
/// callers pass a mutable history and receive the assistant's final text.
#[derive(Clone)]
pub struct Agent {
    config: Config,
    llm: Arc<dyn LlmClient>,
    tools: ToolRegistry,
    system_prompt: String,
    runtime: Option<Arc<Runtime>>,
}

impl Agent {
    /// Create an agent with filesystem/shell tools only (no shared stores).
    pub fn from_config(config: Config) -> Result<Self> {
        let llm = create_llm(&config)?;
        let tools = ToolRegistry::from_config(&config)?;
        Ok(Self::with_parts(config, llm, tools))
    }

    /// Create an agent backed by the complete runtime toolset, shared local
    /// services, policy enforcement and configured MCP servers.
    pub async fn from_runtime(runtime: Arc<Runtime>) -> Result<Self> {
        let config = runtime.config.clone();
        let llm = create_llm(&config)?;
        let tools = ToolRegistry::from_runtime(runtime.clone()).await?;
        let mut system_prompt = config
            .system_prompt
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.to_string());
        if runtime.skills_enabled() {
            let summary = runtime.skills.prompt_summary();
            if !summary.is_empty() {
                system_prompt.push_str(&summary);
            }
        }
        Ok(Self {
            config,
            llm,
            tools,
            system_prompt,
            runtime: Some(runtime),
        })
    }

    pub fn with_parts(config: Config, llm: Arc<dyn LlmClient>, tools: ToolRegistry) -> Self {
        let system_prompt = config
            .system_prompt
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_SYSTEM_PROMPT.to_string());
        Self {
            config,
            llm,
            tools,
            system_prompt,
            runtime: None,
        }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn tools(&self) -> &ToolRegistry {
        &self.tools
    }

    pub fn system_prompt(&self) -> &str {
        &self.system_prompt
    }

    pub fn runtime(&self) -> Option<&Arc<Runtime>> {
        self.runtime.as_ref()
    }

    /// Run one user turn with default context: no events, no cancellation and
    /// approvals denied unless policy allows the tool outright.
    pub async fn run(&self, history: &mut Vec<Message>, user_input: &str) -> Result<String> {
        self.run_with_context(history, user_input, &TurnContext::default())
            .await
    }

    /// Run one user turn and return the final assistant answer.
    ///
    /// History is updated transactionally: on error it is restored to its
    /// state before this call, so a failed provider request doesn't leave a
    /// dangling user message behind.
    pub async fn run_with_context(
        &self,
        history: &mut Vec<Message>,
        user_input: &str,
        ctx: &TurnContext,
    ) -> Result<String> {
        let user_input = user_input.trim();
        if user_input.is_empty() {
            bail!("message is empty");
        }
        let checkpoint = history.len();
        match self.run_inner(history, user_input, ctx).await {
            Ok(reply) => Ok(reply),
            Err(err) => {
                history.truncate(checkpoint);
                Err(err)
            }
        }
    }

    async fn run_inner(
        &self,
        history: &mut Vec<Message>,
        user_input: &str,
        ctx: &TurnContext,
    ) -> Result<String> {
        history.push(Message::User {
            content: user_input.to_string(),
        });
        trim_history(history, self.config.agent.max_history_messages);

        let max_iterations = self.config.agent.max_iterations.max(1);
        for _ in 0..max_iterations {
            let request = self.build_request(history);
            let turn = run_cancellable(ctx, self.llm.chat(request)).await?;

            if !turn.tool_calls.is_empty() {
                let calls = turn.tool_calls.clone();
                history.push(Message::Assistant {
                    content: turn.text.clone(),
                    tool_calls: calls.clone(),
                });

                for call in calls {
                    debug!(tool = %call.name, "executing tool");
                    let result = self
                        .execute_guarded_tool(&call.name, &call.arguments, ctx)
                        .await;
                    let content = match result {
                        Ok(output) => output,
                        Err(err) => format!("Error: {err:#}"),
                    };
                    let content =
                        truncate_bytes(&content, self.config.tools.max_output_bytes.max(1));
                    history.push(Message::Tool {
                        tool_call_id: call.id.clone(),
                        name: call.name.clone(),
                        content,
                    });
                }
                continue;
            }

            let text = turn.text.unwrap_or_default().trim().to_string();
            if text.is_empty() {
                bail!("model returned an empty response");
            }
            history.push(Message::Assistant {
                content: Some(text.clone()),
                tool_calls: Vec::new(),
            });
            trim_history(history, self.config.agent.max_history_messages);
            return Ok(text);
        }

        bail!(
            "agent stopped after {max_iterations} iterations without a final answer \
             (increase agent.max_iterations or simplify the request)"
        );
    }

    async fn execute_guarded_tool(
        &self,
        name: &str,
        args: &Value,
        ctx: &TurnContext,
    ) -> Result<String> {
        let Some(runtime) = &self.runtime else {
            ctx.events
                .emit(AgentEvent::ToolStarted {
                    tool: name.to_string(),
                    arguments: args.clone(),
                })
                .await;
            let result = run_cancellable(ctx, self.tools.execute(name, args)).await;
            let (ok, output) = match &result {
                Ok(output) => (true, output.clone()),
                Err(err) => (false, format!("{err:#}")),
            };
            ctx.events
                .emit(AgentEvent::ToolFinished {
                    tool: name.to_string(),
                    ok,
                    output: truncate_bytes(&output, 2000),
                })
                .await;
            return result;
        };

        let decision = runtime.policy.decision(name, args);
        let journal_args = sanitized_args(name, args);
        if decision == Decision::Deny {
            journal(
                runtime,
                ctx,
                "tool",
                name,
                "denied",
                json!({"arguments": journal_args, "reason": "blocked by policy"}),
            );
            ctx.events
                .emit(AgentEvent::ToolFinished {
                    tool: name.to_string(),
                    ok: false,
                    output: "denied by security policy".into(),
                })
                .await;
            bail!("tool `{name}` denied by security policy");
        }

        if decision == Decision::Ask {
            let reason = "risky tool requires approval".to_string();
            ctx.events
                .emit(AgentEvent::ToolApproval {
                    tool: name.to_string(),
                    arguments: args.clone(),
                    reason: reason.clone(),
                })
                .await;
            let request = ApprovalRequest {
                tool: name.to_string(),
                arguments: args.clone(),
                reason,
            };
            let outcome = run_cancellable_value(ctx, ctx.approver.approve(&request)).await?;
            match outcome {
                ApprovalOutcome::Allow => {
                    journal(
                        runtime,
                        ctx,
                        "approval",
                        name,
                        "approved",
                        json!({"arguments": journal_args}),
                    );
                }
                ApprovalOutcome::Deny => {
                    journal(
                        runtime,
                        ctx,
                        "approval",
                        name,
                        "denied",
                        json!({"arguments": journal_args}),
                    );
                    ctx.events
                        .emit(AgentEvent::ToolFinished {
                            tool: name.to_string(),
                            ok: false,
                            output: "denied by user".into(),
                        })
                        .await;
                    bail!("tool `{name}` was denied by the user");
                }
            }
        } else {
            journal(
                runtime,
                ctx,
                "tool",
                name,
                "allowed",
                json!({"arguments": journal_args}),
            );
        }

        ctx.events
            .emit(AgentEvent::ToolStarted {
                tool: name.to_string(),
                arguments: args.clone(),
            })
            .await;

        let result = if name == "agent_call" {
            run_cancellable(ctx, self.call_subagent(args, ctx)).await
        } else {
            run_cancellable(ctx, self.tools.execute(name, args)).await
        };

        match &result {
            Ok(output) => {
                let detail = redact_secrets(runtime, &truncate_bytes(output, 2000));
                journal(
                    runtime,
                    ctx,
                    "tool_result",
                    name,
                    "ok",
                    json!({"output": detail}),
                );
                ctx.events
                    .emit(AgentEvent::ToolFinished {
                        tool: name.to_string(),
                        ok: true,
                        output: truncate_bytes(output, 2000),
                    })
                    .await;
            }
            Err(err) => {
                let detail = redact_secrets(runtime, &truncate_bytes(&format!("{err:#}"), 2000));
                journal(
                    runtime,
                    ctx,
                    "tool_result",
                    name,
                    "error",
                    json!({"error": detail}),
                );
                ctx.events
                    .emit(AgentEvent::ToolFinished {
                        tool: name.to_string(),
                        ok: false,
                        output: truncate_bytes(&format!("{err:#}"), 2000),
                    })
                    .await;
            }
        }
        result
    }

    async fn call_subagent(&self, args: &Value, ctx: &TurnContext) -> Result<String> {
        let runtime = self
            .runtime
            .as_ref()
            .context("sub-agents require a runtime-backed agent")?;
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .context("agent_call requires string `name`")?;
        let prompt = args
            .get("prompt")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .context("agent_call requires non-empty `prompt`")?;
        let max_depth = self.config.agent.max_depth;
        if ctx.depth >= max_depth {
            bail!("sub-agent recursion limit reached (max_depth={max_depth})");
        }
        if ctx.caller_session.as_deref() == Some(name) {
            bail!("sub-agent `{name}` cannot call itself recursively");
        }
        let profile = runtime
            .agents
            .get(name)
            .with_context(|| format!("sub-agent profile `{name}` not found"))?;

        let mut child_config = self.config.clone();
        if let Some(provider) = profile.provider.as_deref() {
            child_config.provider = Provider::parse(provider)?;
        }
        if let Some(model) = profile.model.as_deref() {
            if !model.trim().is_empty() {
                child_config.model = model.trim().to_string();
            }
        }
        child_config.system_prompt = Some(profile.system_prompt.clone());
        if let Some(iterations) = profile.max_iterations {
            child_config.agent.max_iterations = iterations.max(1);
        }

        let llm = create_llm(&child_config)?;
        let tools = self.tools.filtered(&profile.tools);
        let mut child = Self::with_parts(child_config, llm, tools);
        child.runtime = Some(runtime.clone());
        child.system_prompt = profile.system_prompt.clone();

        let child_ctx = TurnContext {
            approver: ctx.approver.clone(),
            events: ctx.events.clone(),
            cancel: ctx.cancel.clone(),
            depth: ctx.depth + 1,
            session: ctx.session.clone(),
            caller_session: Some(profile.name.clone()),
        };
        let mut history = Vec::new();
        Box::pin(child.run_with_context(&mut history, prompt, &child_ctx)).await
    }

    fn build_request(&self, history: &[Message]) -> ChatRequest {
        let mut system = self.system_prompt.clone();
        if let Some(runtime) = &self.runtime {
            if runtime.memory_enabled() {
                if let Some(last_user) = history.iter().rev().find_map(|m| match m {
                    Message::User { content } => Some(content.as_str()),
                    _ => None,
                }) {
                    let hits: Vec<_> = runtime
                        .memory
                        .deep_recall(last_user, 3)
                        .into_iter()
                        .filter(|h| h.score >= 0.48)
                        .collect();
                    if !hits.is_empty() {
                        system.push_str("\n\nRelevant saved memories (Deep Memory):\n");
                        for hit in hits {
                            system.push_str(&format!("- {}\n", hit.item.text));
                        }
                    }
                }
            }
        }
        ChatRequest {
            model: self.config.model.clone(),
            system,
            messages: history.to_vec(),
            tools: self.tools.specs(),
            max_tokens: self.config.agent.max_tokens,
            temperature: self.config.agent.temperature,
        }
    }
}

async fn run_cancellable<T, F>(ctx: &TurnContext, future: F) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    if let Some(cancel) = ctx.cancel.clone() {
        tokio::select! {
            _ = cancel.cancelled() => bail!("request cancelled"),
            result = future => result,
        }
    } else {
        future.await
    }
}

async fn run_cancellable_value<T, F>(ctx: &TurnContext, future: F) -> Result<T>
where
    F: Future<Output = T>,
{
    if let Some(cancel) = ctx.cancel.clone() {
        tokio::select! {
            _ = cancel.cancelled() => bail!("request cancelled"),
            result = future => Ok(result),
        }
    } else {
        Ok(future.await)
    }
}

fn sanitized_args(tool: &str, args: &Value) -> Value {
    let mut value = args.clone();
    if tool == "secret_set" {
        if let Some(object) = value.as_object_mut() {
            object.insert("value".into(), json!("<redacted>"));
        }
    }
    value
}

fn redact_secrets(runtime: &Runtime, text: &str) -> String {
    let mut output = text.to_string();
    for name in runtime.secrets.list() {
        if let Ok(secret) = runtime.secrets.get(&name) {
            let secret = secret.trim();
            if secret.len() >= 4 && output.contains(secret) {
                output = output.replace(secret, "<secret>");
            }
        }
    }
    output
}

fn journal(
    runtime: &Runtime,
    ctx: &TurnContext,
    event: &str,
    tool: &str,
    decision: &str,
    details: Value,
) {
    let mut entry = crate::journal::JournalEntry::new(event)
        .actor("agent")
        .tool(tool)
        .decision(decision)
        .details(details);
    if let Some(session) = &ctx.session {
        entry = entry.session(session.clone());
    }
    if let Err(err) = runtime.journal.append(&entry) {
        warn!("failed to append journal entry: {err:#}");
    }
}

/// Drop old messages from the front without starting history in the middle of
/// a tool exchange or with an orphaned tool result.
fn trim_history(history: &mut Vec<Message>, max_messages: usize) {
    let max_messages = max_messages.max(1);
    if history.len() <= max_messages {
        return;
    }
    let mut drain_count = history.len() - max_messages;
    while drain_count < history.len() && !matches!(history[drain_count], Message::User { .. }) {
        drain_count += 1;
    }
    if drain_count < history.len() {
        history.drain(0..drain_count);
        return;
    }
    // No user message at or after the target index (e.g. max_messages=1):
    // keep the last user turn and everything that followed it.
    let last_user = history
        .iter()
        .rposition(|message| matches!(message, Message::User { .. }))
        .unwrap_or(history.len());
    if last_user > 0 {
        history.drain(0..last_user);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::{AssistantTurn, ToolCall};
    use crate::tools::ToolRegistry;
    use async_trait::async_trait;
    use serde_json::json;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct MockLlm {
        responses: Mutex<VecDeque<Result<AssistantTurn, String>>>,
        requests: Mutex<Vec<ChatRequest>>,
    }

    impl MockLlm {
        fn new(responses: Vec<Result<AssistantTurn, String>>) -> Self {
            Self {
                responses: Mutex::new(responses.into()),
                requests: Mutex::new(Vec::new()),
            }
        }

        fn requests(&self) -> Vec<ChatRequest> {
            self.requests.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl LlmClient for MockLlm {
        async fn chat(&self, req: ChatRequest) -> Result<AssistantTurn> {
            self.requests.lock().unwrap().push(req);
            match self.responses.lock().unwrap().pop_front() {
                Some(Ok(turn)) => Ok(turn),
                Some(Err(err)) => bail!(err),
                None => bail!("no scripted response left"),
            }
        }
    }

    fn text_turn(text: &str) -> AssistantTurn {
        AssistantTurn {
            text: Some(text.to_string()),
            tool_calls: Vec::new(),
            finish_reason: Some("stop".into()),
        }
    }

    fn setup(
        responses: Vec<Result<AssistantTurn, String>>,
    ) -> (tempfile::TempDir, Arc<MockLlm>, Agent) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.tools.workspace_dir = Some(dir.path().join("workspace"));
        let tools = ToolRegistry::from_config(&cfg).unwrap();
        let llm = Arc::new(MockLlm::new(responses));
        let agent = Agent::with_parts(cfg, llm.clone(), tools);
        (dir, llm, agent)
    }

    #[tokio::test]
    async fn tool_loop_executes_files_and_returns_answer() {
        let call = ToolCall {
            id: "call_1".into(),
            name: "write_file".into(),
            arguments: json!({"path": "a.txt", "content": "hello from tool"}),
        };
        let (_dir, llm, agent) = setup(vec![
            Ok(AssistantTurn {
                text: None,
                tool_calls: vec![call],
                finish_reason: Some("tool_calls".into()),
            }),
            Ok(text_turn("готово")),
        ]);

        let mut history = Vec::new();
        let answer = agent.run(&mut history, "создай файл").await.unwrap();
        assert_eq!(answer, "готово");
        assert_eq!(history.len(), 4);
        match &history[2] {
            Message::Tool { name, content, .. } => {
                assert_eq!(name, "write_file");
                assert!(content.contains("Wrote"));
            }
            other => panic!("unexpected message: {other:?}"),
        }
        match &history[3] {
            Message::Assistant {
                content,
                tool_calls,
            } => {
                assert_eq!(content.as_deref(), Some("готово"));
                assert!(tool_calls.is_empty());
            }
            other => panic!("unexpected message: {other:?}"),
        }

        let requests = llm.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].tools.iter().any(|t| t.name == "write_file"));
        assert!(matches!(
            requests[1].messages.last(),
            Some(Message::Tool { .. })
        ));

        let written =
            std::fs::read_to_string(agent.config().tools.resolved_workspace_dir().join("a.txt"))
                .unwrap();
        assert_eq!(written, "hello from tool");
    }

    #[tokio::test]
    async fn tool_error_is_fed_back_to_the_model() {
        let call = ToolCall {
            id: "call_bad".into(),
            name: "read_file".into(),
            arguments: json!({"path": "../secret"}),
        };
        let (_dir, llm, agent) = setup(vec![
            Ok(AssistantTurn {
                text: Some("trying".into()),
                tool_calls: vec![call],
                finish_reason: None,
            }),
            Ok(text_turn("Не получилось: путь вне workspace.")),
        ]);

        let mut history = Vec::new();
        let answer = agent.run(&mut history, "прочитай ../secret").await.unwrap();
        assert!(answer.contains("Не получилось"));

        let requests = llm.requests();
        let tool_message = requests[1].messages.last().unwrap();
        match tool_message {
            Message::Tool { content, .. } => {
                assert!(content.starts_with("Error:"));
                assert!(content.contains("escapes the workspace"));
            }
            other => panic!("unexpected message: {other:?}"),
        }
    }

    #[tokio::test]
    async fn provider_failure_rolls_back_history() {
        let (_dir, _llm, agent) = setup(vec![Err("network down".into())]);
        let mut history = vec![Message::User {
            content: "old".into(),
        }];
        let err = agent.run(&mut history, "new message").await.unwrap_err();
        assert!(err.to_string().contains("network down"));
        assert_eq!(history.len(), 1);
        assert!(matches!(&history[0], Message::User { content } if content == "old"));
    }

    #[tokio::test]
    async fn empty_answer_and_too_many_iterations_are_errors() {
        let (_dir, _llm, agent) = setup(vec![Ok(AssistantTurn {
            text: Some("   ".into()),
            tool_calls: Vec::new(),
            finish_reason: None,
        })]);
        let mut history = Vec::new();
        assert!(agent.run(&mut history, "hi").await.is_err());
        assert!(history.is_empty());

        let call = ToolCall {
            id: "loop".into(),
            name: "list_dir".into(),
            arguments: json!({"path": "."}),
        };
        let (dir, _llm2, mut agent2) = setup(
            (0..20)
                .map(|i| {
                    Ok(AssistantTurn {
                        text: Some(format!("step {i}")),
                        tool_calls: vec![call.clone()],
                        finish_reason: None,
                    })
                })
                .collect(),
        );
        agent2.config.agent.max_iterations = 2;
        let mut history = Vec::new();
        let err = agent2.run(&mut history, "loop").await.unwrap_err();
        assert!(err.to_string().contains("iterations"));
        assert!(history.is_empty());
        drop(dir);
    }

    #[tokio::test]
    async fn empty_user_input_is_rejected() {
        let (_dir, _llm, agent) = setup(vec![]);
        let mut history = Vec::new();
        assert!(agent.run(&mut history, "   ").await.is_err());
        assert!(history.is_empty());
    }

    #[tokio::test]
    async fn ask_policy_uses_approver_and_journals_decision() {
        use crate::security::AllowAll;
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.tools.workspace_dir = Some(dir.path().join("ws"));
        cfg.tools.shell = true;
        cfg.tools.web = false;
        cfg.api_key = Some("test-key".into());
        let runtime = Runtime::load_in(cfg.clone(), dir.path().join("data")).unwrap();
        let llm = Arc::new(MockLlm::new(vec![
            Ok(AssistantTurn {
                text: None,
                tool_calls: vec![ToolCall {
                    id: "c1".into(),
                    name: "shell".into(),
                    arguments: json!({"command": "echo approved-ok"}),
                }],
                finish_reason: Some("tool_calls".into()),
            }),
            Ok(text_turn("done")),
        ]));
        let tools = ToolRegistry::from_runtime(runtime.clone()).await.unwrap();
        let mut agent = Agent::with_parts(cfg, llm, tools);
        agent.runtime = Some(runtime.clone());
        let ctx = TurnContext::new(Arc::new(AllowAll)).with_session("test:ask");
        let mut history = Vec::new();
        let answer = agent
            .run_with_context(&mut history, "run echo", &ctx)
            .await
            .unwrap();
        assert_eq!(answer, "done");
        match &history[2] {
            Message::Tool { content, .. } => {
                assert!(content.contains("approved-ok"), "{content}");
            }
            other => panic!("unexpected message: {other:?}"),
        }
        let entries = runtime.journal.tail(20).unwrap();
        assert!(entries.iter().any(|entry| {
            entry.tool.as_deref() == Some("shell") && entry.decision.as_deref() == Some("approved")
        }));
    }

    #[tokio::test]
    async fn runtime_policy_denies_shell_without_approval() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.tools.workspace_dir = Some(dir.path().join("ws"));
        cfg.tools.shell = true;
        cfg.tools.web = false;
        cfg.api_key = Some("test-key".into());
        let runtime = Runtime::load_in(cfg, dir.path().join("data")).unwrap();
        let agent = Agent::from_runtime(runtime).await.unwrap();
        assert!(agent.tools().spec_names().contains(&"memory_add"));

        let call = ToolCall {
            id: "c1".into(),
            name: "shell".into(),
            arguments: json!({"command": "echo hi"}),
        };
        // Policy is tested directly with a default (deny-all) turn context.
        let err = agent
            .execute_guarded_tool("shell", &call.arguments, &TurnContext::default())
            .await
            .unwrap_err();
        assert!(err.to_string().contains("denied"));
    }
}
