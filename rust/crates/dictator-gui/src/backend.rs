use crate::tts::TtsController;
use async_trait::async_trait;
use chrono::Utc;
use dictator::{api, bot, scheduler};
use dictator_core::dictation::{build_cleanup_prompt, preserve_digits_guard};
use dictator_core::session::SessionStore;
use dictator_core::transcribe::transcribe_file;
use dictator_core::{
    Agent, AgentEvent, ApprovalOutcome, ApprovalRequest, Approver, Config, EventSink, Provider,
    Runtime, TurnContext,
};
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct PendingApproval {
    pub tool: String,
    pub reason: String,
    pub arguments_pretty: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolTraceState {
    Running,
    WaitingApproval,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone)]
pub struct ToolTraceItem {
    pub tool: String,
    pub args_summary: String,
    pub state: ToolTraceState,
    pub output_preview: String,
}

pub enum BackendEvent {
    DaemonStarted {
        bot_running: bool,
        api_running: bool,
        scheduler_running: bool,
    },
    DaemonStopped {
        reason: Option<String>,
    },
    ChatProgress {
        session: String,
        status: String,
    },
    ChatToolEvent {
        session: String,
        item: ToolTraceItem,
    },
    ChatReply {
        session: String,
        answer: String,
    },
    ChatError {
        session: String,
        error: String,
    },
    ApprovalRequested {
        approval: PendingApproval,
        responder: oneshot::Sender<ApprovalDecision>,
    },
    DictationDone {
        text: String,
        raw_text: String,
        duration_ms: u64,
        copied: bool,
        send_to_chat: bool,
    },
    DictationError(String),
    ConsoleOutput {
        command: String,
        output: String,
        exit_ok: bool,
    },
    ProviderCheckResult {
        provider: Provider,
        ok: bool,
        message: String,
    },
    UpdateCheckResult {
        message: String,
    },
    MemoryAnswer(String),
    BriefingReady(String),
    TtsFinished,
    TtsError(String),
    WhisperModelProgress {
        filename: String,
        downloaded: u64,
        total: u64,
    },
    WhisperModelReady {
        filename: String,
    },
    WhisperModelError {
        filename: String,
        error: String,
    },
    SandboxSelfTestDone(dictator_core::sandbox::SandboxSelfTestResult),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    AllowOnce,
    AllowAlways,
    Deny,
}

struct GuiApprover {
    tx: mpsc::Sender<BackendEvent>,
    runtime: Arc<Runtime>,
}

#[async_trait]
impl Approver for GuiApprover {
    async fn approve(&self, request: &ApprovalRequest) -> ApprovalOutcome {
        let (resp_tx, resp_rx) = oneshot::channel();
        let approval = PendingApproval {
            tool: request.tool.clone(),
            reason: request.reason.clone(),
            arguments_pretty: serde_json::to_string_pretty(&request.arguments)
                .unwrap_or_else(|_| request.arguments.to_string()),
        };
        if self
            .tx
            .send(BackendEvent::ApprovalRequested {
                approval,
                responder: resp_tx,
            })
            .is_err()
        {
            return ApprovalOutcome::Deny;
        }
        match tokio::time::timeout(std::time::Duration::from_secs(180), resp_rx).await {
            Ok(Ok(ApprovalDecision::AllowOnce)) => ApprovalOutcome::Allow,
            Ok(Ok(ApprovalDecision::AllowAlways)) => {
                let _ = self.runtime.policy.allow_tool_always(&request.tool);
                ApprovalOutcome::Allow
            }
            _ => ApprovalOutcome::Deny,
        }
    }
}

struct GuiEventSink {
    session: String,
    tx: mpsc::Sender<BackendEvent>,
}

fn compact_snippet(s: &str, max_chars: usize) -> String {
    let one_line: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() > max_chars {
        format!("{}…", one_line.chars().take(max_chars).collect::<String>())
    } else {
        one_line
    }
}

#[async_trait]
impl EventSink for GuiEventSink {
    async fn emit(&self, event: AgentEvent) {
        let (status, trace) = match event {
            AgentEvent::ToolStarted { tool, arguments } => {
                let args_summary = compact_snippet(&arguments.to_string(), 90);
                (
                    format!("Running `{tool}`…"),
                    ToolTraceItem {
                        tool,
                        args_summary,
                        state: ToolTraceState::Running,
                        output_preview: String::new(),
                    },
                )
            }
            AgentEvent::ToolApproval {
                tool,
                arguments,
                reason,
            } => {
                let args_summary = compact_snippet(&arguments.to_string(), 90);
                (
                    format!("Awaiting approval for `{tool}`…"),
                    ToolTraceItem {
                        tool,
                        args_summary,
                        state: ToolTraceState::WaitingApproval,
                        output_preview: reason,
                    },
                )
            }
            AgentEvent::ToolFinished { tool, ok, output } => (
                if ok {
                    format!("Completed `{tool}`")
                } else {
                    format!("`{tool}` returned error")
                },
                ToolTraceItem {
                    tool,
                    args_summary: String::new(),
                    state: if ok {
                        ToolTraceState::Succeeded
                    } else {
                        ToolTraceState::Failed
                    },
                    output_preview: compact_snippet(&output, 160),
                },
            ),
        };
        let _ = self.tx.send(BackendEvent::ChatProgress {
            session: self.session.clone(),
            status,
        });
        let _ = self.tx.send(BackendEvent::ChatToolEvent {
            session: self.session.clone(),
            item: trace,
        });
    }
}

struct SharedCore {
    config_fingerprint: String,
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    sessions: Arc<tokio::sync::Mutex<SessionStore>>,
}

type SharedCoreSlot = Arc<tokio::sync::Mutex<Option<SharedCore>>>;

async fn acquire_shared_core(
    slot: &SharedCoreSlot,
    config: &Config,
) -> anyhow::Result<(
    Arc<Runtime>,
    Arc<Agent>,
    Arc<tokio::sync::Mutex<SessionStore>>,
)> {
    let fingerprint = serde_json::to_string(config).unwrap_or_default();
    let mut guard = slot.lock().await;
    if let Some(core) = guard.as_ref() {
        if core.config_fingerprint == fingerprint {
            return Ok((
                core.runtime.clone(),
                core.agent.clone(),
                core.sessions.clone(),
            ));
        }
    }
    let runtime = Runtime::load(config.clone())?;
    let agent = Arc::new(Agent::from_runtime(runtime.clone()).await?);
    let sessions = Arc::new(tokio::sync::Mutex::new(SessionStore::load(
        runtime.data_dir.join("sessions.json"),
    )?));
    *guard = Some(SharedCore {
        config_fingerprint: fingerprint,
        runtime: runtime.clone(),
        agent: agent.clone(),
        sessions: sessions.clone(),
    });
    Ok((runtime, agent, sessions))
}

pub struct BackendBridge {
    rt: tokio::runtime::Runtime,
    tx: mpsc::Sender<BackendEvent>,
    rx: mpsc::Receiver<BackendEvent>,
    shared: SharedCoreSlot,
    daemon_shutdown: Option<CancellationToken>,
    chat_cancel: Option<CancellationToken>,
    tts: TtsController,
}

impl BackendBridge {
    pub fn new() -> anyhow::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()?;
        let (tx, rx) = mpsc::channel();
        Ok(Self {
            rt,
            tx,
            rx,
            shared: Arc::new(tokio::sync::Mutex::new(None)),
            daemon_shutdown: None,
            chat_cancel: None,
            tts: TtsController::new(),
        })
    }

    /// Invalidates the cached Runtime/Agent/SessionStore so the next request picks up
    /// updated configuration or external session resets.
    pub fn invalidate_shared_core(&self) {
        let slot = self.shared.clone();
        self.rt.spawn(async move {
            let mut guard = slot.lock().await;
            *guard = None;
        });
    }

    pub fn poll_events(&self) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn speak(&self, config: Config, text: String) {
        let tts = self.tts.clone();
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            match tts.speak(&config, &text).await {
                Ok(()) => {
                    let _ = tx.send(BackendEvent::TtsFinished);
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::TtsError(format!("{err:#}")));
                }
            }
        });
    }

    pub fn stop_speaking(&self) {
        self.tts.stop();
    }

    pub fn start_daemon(&mut self, config: Config) {
        self.stop_daemon();
        let token = CancellationToken::new();
        self.daemon_shutdown = Some(token.clone());
        let tx = self.tx.clone();
        let shared = self.shared.clone();

        self.rt.spawn(async move {
            let (runtime, agent, _sessions) = match acquire_shared_core(&shared, &config).await {
                Ok(triple) => triple,
                Err(err) => {
                    let _ = tx.send(BackendEvent::DaemonStopped {
                        reason: Some(format!("Core init failed: {err:#}")),
                    });
                    return;
                }
            };

            let mut handles = Vec::new();
            let scheduler_running = config.automations.enabled;
            if scheduler_running {
                let r = runtime.clone();
                let a = agent.clone();
                let t = token.clone();
                handles.push(tokio::spawn(async move {
                    if let Err(err) = scheduler::run_loop_with_agent(r, a, t).await {
                        tracing::warn!("scheduler exited: {err:#}");
                    }
                }));
            }

            let api_running = config.api.enabled;
            if api_running {
                let r = runtime.clone();
                let a = agent.clone();
                let t = token.clone();
                handles.push(tokio::spawn(async move {
                    if let Err(err) = api::serve(r, a, Some(t)).await {
                        tracing::warn!("HTTP API exited: {err:#}");
                    }
                }));
            }

            let bot_running = config.telegram.enabled && config.telegram.resolved_token().is_some();
            let _ = tx.send(BackendEvent::DaemonStarted {
                bot_running,
                api_running,
                scheduler_running,
            });

            let stop_reason = if bot_running {
                match bot::run_bot_with_shutdown(config, runtime, agent, token.clone()).await {
                    Ok(()) => None,
                    Err(err) => Some(format!("Telegram bot error: {err:#}")),
                }
            } else {
                token.cancelled().await;
                None
            };

            token.cancel();
            for handle in handles {
                let _ = handle.await;
            }
            let _ = tx.send(BackendEvent::DaemonStopped {
                reason: stop_reason,
            });
        });
    }

    pub fn stop_daemon(&mut self) {
        if let Some(token) = self.daemon_shutdown.take() {
            token.cancel();
        }
    }

    pub fn cancel_chat(&mut self) {
        if let Some(token) = self.chat_cancel.take() {
            token.cancel();
        }
    }

    pub fn send_chat(&mut self, config: Config, session: String, prompt: String) {
        let cancel = CancellationToken::new();
        self.chat_cancel = Some(cancel.clone());
        let tx = self.tx.clone();
        let shared = self.shared.clone();

        self.rt.spawn(async move {
            let (runtime, agent, sessions) = match acquire_shared_core(&shared, &config).await {
                Ok(triple) => triple,
                Err(err) => {
                    let _ = tx.send(BackendEvent::ChatError {
                        session,
                        error: format!("{err:#}"),
                    });
                    return;
                }
            };

            let mut history = {
                let store = sessions.lock().await;
                store
                    .get(&session)
                    .map(|s| s.messages.clone())
                    .unwrap_or_default()
            };

            let approver = Arc::new(GuiApprover {
                tx: tx.clone(),
                runtime: runtime.clone(),
            });
            let sink = Arc::new(GuiEventSink {
                session: session.clone(),
                tx: tx.clone(),
            });
            let ctx = TurnContext::new(approver)
                .with_session(session.clone())
                .with_events(sink)
                .with_cancel(cancel);

            match agent.run_with_context(&mut history, &prompt, &ctx).await {
                Ok(answer) => {
                    {
                        let mut store = sessions.lock().await;
                        let sess = store.session_mut(&session);
                        sess.messages = history;
                        sess.updated_at = Some(Utc::now().to_rfc3339());
                        let _ = store.save();
                    }
                    let _ = tx.send(BackendEvent::ChatReply { session, answer });
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::ChatError {
                        session,
                        error: format!("{err:#}"),
                    });
                }
            }
        });
    }

    /// Generates an executive "Pocket Jarvis" briefing from current tasks, automations,
    /// saved memories, and system health. Uses the AI model when configured, with an instant
    /// offline structured fallback when no API key is set yet.
    pub fn generate_briefing(
        &self,
        config: Config,
        tasks: Vec<String>,
        automations: Vec<String>,
        memories: Vec<String>,
        system_line: String,
        lang_ru: bool,
    ) {
        let tx = self.tx.clone();
        let shared = self.shared.clone();
        self.rt.spawn(async move {
            let offline_fallback = || {
                let mut lines = Vec::new();
                if lang_ru {
                    lines.push(format!("Сводка Jarvis · {system_line}"));
                    if tasks.is_empty() {
                        lines.push("• Открытых задач нет — отличный момент запланировать фокус дня.".to_string());
                    } else {
                        lines.push(format!("• Открытые задачи ({}): {}", tasks.len(), tasks.join("; ")));
                    }
                    if !automations.is_empty() {
                        lines.push(format!("• Автоматизации ({}): {}", automations.len(), automations.join("; ")));
                    }
                    if !memories.is_empty() {
                        lines.push(format!("• Свежие факты в памяти: {}", memories.join("; ")));
                    }
                } else {
                    lines.push(format!("Jarvis Briefing · {system_line}"));
                    if tasks.is_empty() {
                        lines.push("• No open tasks — clean slate for deep focus.".to_string());
                    } else {
                        lines.push(format!("• Open tasks ({}): {}", tasks.len(), tasks.join("; ")));
                    }
                    if !automations.is_empty() {
                        lines.push(format!("• Active automations ({}): {}", automations.len(), automations.join("; ")));
                    }
                    if !memories.is_empty() {
                        lines.push(format!("• Recent memories: {}", memories.join("; ")));
                    }
                }
                lines.join("\n")
            };

            let has_llm = config.provider == Provider::Ollama
                || config.resolved_api_key().is_some()
                || (config.provider == Provider::Codex
                    && dictator_core::llm::codex::is_codex_cli_available());
            if !has_llm {
                let _ = tx.send(BackendEvent::BriefingReady(offline_fallback()));
                return;
            }

            let prompt = if lang_ru {
                format!(
                    "Ты — карманный AI-ассистент Dictator (в стиле Джарвиса). Сделай сверхкраткий, бодрый утренний/текущий брифинг на русском (3-5 пунктов, без лишней воды) на основе данных:\nСистема: {system_line}\nОткрытые задачи: {}\nАвтоматизации: {}\nНедавняя память: {}",
                    if tasks.is_empty() { "нет".to_string() } else { tasks.join("; ") },
                    if automations.is_empty() { "нет".to_string() } else { automations.join("; ") },
                    if memories.is_empty() { "нет".to_string() } else { memories.join("; ") },
                )
            } else {
                format!(
                    "You are Dictator, a concise personal Pocket Jarvis assistant. Give a sharp 3-5 bullet executive briefing based on:\nSystem: {system_line}\nOpen tasks: {}\nActive automations: {}\nRecent memories: {}",
                    if tasks.is_empty() { "none".to_string() } else { tasks.join("; ") },
                    if automations.is_empty() { "none".to_string() } else { automations.join("; ") },
                    if memories.is_empty() { "none".to_string() } else { memories.join("; ") },
                )
            };

            if let Ok((_, agent, _)) = acquire_shared_core(&shared, &config).await {
                let mut history = Vec::new();
                let ctx = TurnContext::new(Arc::new(dictator_core::DenyAll));
                if let Ok(answer) = agent
                    .run_with_context(&mut history, &prompt, &ctx)
                    .await
                {
                    let _ = tx.send(BackendEvent::BriefingReady(answer));
                    return;
                }
            }
            let _ = tx.send(BackendEvent::BriefingReady(offline_fallback()));
        });
    }

    pub fn download_whisper_model(&self, filename: String) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let Some(spec) = dictator_core::offline_stt::find_model_spec(&filename) else {
                let _ = tx.send(BackendEvent::WhisperModelError {
                    filename,
                    error: "Unknown Whisper model".to_string(),
                });
                return;
            };
            let tx_prog = tx.clone();
            let fname_prog = spec.filename.to_string();
            let mut last_emit = std::time::Instant::now();
            match dictator_core::offline_stt::download_model(spec, move |downloaded, total| {
                if last_emit.elapsed().as_millis() >= 120 || downloaded >= total {
                    last_emit = std::time::Instant::now();
                    let _ = tx_prog.send(BackendEvent::WhisperModelProgress {
                        filename: fname_prog.clone(),
                        downloaded,
                        total,
                    });
                }
            })
            .await
            {
                Ok(_) => {
                    let _ = tx.send(BackendEvent::WhisperModelReady {
                        filename: spec.filename.to_string(),
                    });
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::WhisperModelError {
                        filename: spec.filename.to_string(),
                        error: format!("{err:#}"),
                    });
                }
            }
        });
    }

    pub fn transcribe_wav(
        &self,
        config: Config,
        wav_path: PathBuf,
        duration_ms: u64,
        send_to_chat: bool,
    ) {
        let tx = self.tx.clone();
        let shared = self.shared.clone();
        self.rt.spawn(async move {
            let fallback_key = config.resolved_api_key();
            let raw_text =
                match transcribe_file(&config.transcription, fallback_key, &wav_path).await {
                    Ok(text) => text,
                    Err(err) => {
                        let _ = std::fs::remove_file(&wav_path);
                        let _ = tx.send(BackendEvent::DictationError(format!("{err:#}")));
                        return;
                    }
                };
            let _ = std::fs::remove_file(&wav_path);

            let mut final_text = raw_text.clone();
            if config.dictation.clean_up_with_ai && !raw_text.trim().is_empty() {
                if let Ok((_, agent, _)) = acquire_shared_core(&shared, &config).await {
                    let cleanup_prompt =
                        build_cleanup_prompt(&raw_text, &config.dictation.vocabulary);
                    let mut empty_history = Vec::new();
                    let ctx = TurnContext::new(Arc::new(dictator_core::DenyAll));
                    if let Ok(cleaned) = agent
                        .run_with_context(&mut empty_history, &cleanup_prompt, &ctx)
                        .await
                    {
                        let guarded = preserve_digits_guard(&raw_text, &cleaned);
                        if !guarded.is_empty() {
                            final_text = guarded;
                        }
                    }
                }
            }

            let copied = crate::platform::copy_to_clipboard(&final_text).is_ok();
            let _ = tx.send(BackendEvent::DictationDone {
                text: final_text,
                raw_text,
                duration_ms,
                copied,
                send_to_chat,
            });
        });
    }

    pub fn run_console_command(
        &self,
        workspace: PathBuf,
        sandbox: dictator_core::config::SandboxConfig,
        timeout_secs: u64,
        command: String,
    ) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let result = dictator_core::sandbox::run_sandboxed_shell(
                &workspace,
                &command,
                &sandbox,
                timeout_secs.max(5),
            )
            .await;
            match result {
                Ok(out) => {
                    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
                    let err = String::from_utf8_lossy(&out.stderr);
                    if !err.trim().is_empty() {
                        if !text.is_empty() && !text.ends_with('\n') {
                            text.push('\n');
                        }
                        text.push_str(&err);
                    }
                    if text.trim().is_empty() {
                        text = if out.status.success() {
                            "(no output)".to_string()
                        } else {
                            format!("(exited with {})", out.status)
                        };
                    }
                    let _ = tx.send(BackendEvent::ConsoleOutput {
                        command,
                        output: text,
                        exit_ok: out.status.success(),
                    });
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::ConsoleOutput {
                        command,
                        output: format!("Sandboxed shell error: {err:#}"),
                        exit_ok: false,
                    });
                }
            }
        });
    }

    pub fn check_provider_connection(&self, provider: Provider, base_url: String, api_key: String) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            // OpenAI Codex works either with an API key (Responses API) OR with local `codex` CLI + ChatGPT OAuth!
            if provider == Provider::Codex && api_key.trim().is_empty() {
                let (ok, message) = tokio::task::spawn_blocking(|| {
                    if let Some(ver) = dictator_core::llm::codex::detect_codex_cli_version() {
                        if dictator_core::llm::codex::has_codex_oauth_file() {
                            (
                                true,
                                format!("OpenAI Codex CLI ready ({ver} · ChatGPT OAuth detected)"),
                            )
                        } else {
                            (
                                true,
                                format!(
                                    "OpenAI Codex CLI found ({ver}) — run `codex login` if not signed in"
                                ),
                            )
                        }
                    } else {
                        (
                            false,
                            "Codex CLI not found. Install `npm i -g @openai/codex && codex login` or enter OPENAI_API_KEY."
                                .to_string(),
                        )
                    }
                })
                .await
                .unwrap_or((false, "Failed to probe Codex CLI".to_string()));
                let _ = tx.send(BackendEvent::ProviderCheckResult {
                    provider,
                    ok,
                    message,
                });
                return;
            }

            let base = if base_url.trim().is_empty() {
                provider.default_base_url().to_string()
            } else {
                base_url.trim().trim_end_matches('/').to_string()
            };
            let url = format!("{base}/models");
            let client = match reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .build()
            {
                Ok(c) => c,
                Err(err) => {
                    let _ = tx.send(BackendEvent::ProviderCheckResult {
                        provider,
                        ok: false,
                        message: format!("HTTP client error: {err}"),
                    });
                    return;
                }
            };
            let mut req = client.get(&url);
            match provider {
                Provider::Anthropic => {
                    req = req
                        .header("x-api-key", api_key)
                        .header("anthropic-version", "2023-06-01");
                }
                Provider::Ollama => {}
                _ => {
                    if !api_key.trim().is_empty() {
                        req = req.bearer_auth(api_key.trim());
                    }
                }
            }
            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        let _ = tx.send(BackendEvent::ProviderCheckResult {
                            provider,
                            ok: true,
                            message: format!("Connected to {} ({status})", provider.display_name()),
                        });
                    } else {
                        let _ = tx.send(BackendEvent::ProviderCheckResult {
                            provider,
                            ok: false,
                            message: format!("{} returned HTTP {status}", provider.display_name()),
                        });
                    }
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::ProviderCheckResult {
                        provider,
                        ok: false,
                        message: format!("Connection failed: {err}"),
                    });
                }
            }
        });
    }

    pub fn run_sandbox_self_test(
        &self,
        workspace: PathBuf,
        cfg: dictator_core::config::SandboxConfig,
    ) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = dictator_core::sandbox::run_sandbox_self_test(&workspace, &cfg).await;
            let _ = tx.send(BackendEvent::SandboxSelfTestDone(res));
        });
    }

    pub fn ask_memory(&self, config: Config, question: String, context_facts: Vec<String>) {
        let tx = self.tx.clone();
        let shared = self.shared.clone();
        self.rt.spawn(async move {
            if context_facts.is_empty() {
                let _ = tx.send(BackendEvent::MemoryAnswer(
                    "No matching memories found yet.".to_string(),
                ));
                return;
            }
            let prompt = format!(
                "Answer the user's question concisely based ONLY on these saved memories:\n{}\n\nQuestion: {question}",
                context_facts
                    .iter()
                    .map(|f| format!("- {f}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            if let Ok((_, agent, _)) = acquire_shared_core(&shared, &config).await {
                let mut history = Vec::new();
                let ctx = TurnContext::new(Arc::new(dictator_core::DenyAll));
                if let Ok(ans) = agent
                    .run_with_context(&mut history, &prompt, &ctx)
                    .await
                {
                    let _ = tx.send(BackendEvent::MemoryAnswer(ans));
                    return;
                }
            }
            let _ = tx.send(BackendEvent::MemoryAnswer(format!(
                "Matching memories:\n• {}",
                context_facts.join("\n• ")
            )));
        });
    }

    pub fn check_updates(&self) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let client = match reqwest::Client::builder()
                .user_agent(concat!("dictator-gui/", env!("CARGO_PKG_VERSION")))
                .timeout(std::time::Duration::from_secs(10))
                .build()
            {
                Ok(c) => c,
                Err(err) => {
                    let _ = tx.send(BackendEvent::UpdateCheckResult {
                        message: format!("Update check failed: {err}"),
                    });
                    return;
                }
            };
            let url = "https://api.github.com/repos/dr-lexus-dr/Dictator-Telegram/releases/latest";
            match client.get(url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(json) = resp.json::<serde_json::Value>().await {
                        let tag = json["tag_name"].as_str().map(ToOwned::to_owned);
                        let current = format!("v{}", env!("CARGO_PKG_VERSION"));
                        let msg = match &tag {
                            Some(t) if t == &current => format!("You are up to date ({current})."),
                            Some(t) => format!("New release available: {t} (current: {current})."),
                            None => format!("Running {current}."),
                        };
                        let _ = tx.send(BackendEvent::UpdateCheckResult { message: msg });
                    }
                }
                Ok(resp) => {
                    let _ = tx.send(BackendEvent::UpdateCheckResult {
                        message: format!("GitHub Releases returned HTTP {}", resp.status()),
                    });
                }
                Err(err) => {
                    let _ = tx.send(BackendEvent::UpdateCheckResult {
                        message: format!("Could not reach GitHub: {err}"),
                    });
                }
            }
        });
    }
}
