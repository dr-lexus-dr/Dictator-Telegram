use dictator::{api, bot, scheduler};

use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use clap::{ArgAction, Parser, Subcommand};
use dictator_core::paths;
use dictator_core::session::SessionStore;
use dictator_core::telegram::PairingManager;
use dictator_core::{
    Agent, ApprovalOutcome, ApprovalRequest, Approver, Config, Provider, Runtime, TurnContext,
};
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::AsyncBufReadExt;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

#[derive(Parser, Debug)]
#[command(
    name = "dictator",
    version,
    about = "Dictator — личный AI-ассистент для Linux и Windows"
)]
struct Cli {
    /// Путь к config.toml (по умолчанию — платформенный каталог или DICTATOR_CONFIG)
    #[arg(long, global = true, env = "DICTATOR_CONFIG", value_name = "PATH")]
    config: Option<PathBuf>,

    /// Подробный лог в stderr: -v — info, -vv — debug
    #[arg(short, long, global = true, action = ArgAction::Count)]
    verbose: u8,

    /// Автоматически подтверждать запросы инструментов в этом запуске
    #[arg(long, global = true)]
    yes: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Создать config.toml, каталог данных и workspace
    Init {
        /// Перезаписать существующий config.toml
        #[arg(long)]
        force: bool,
    },
    /// Проверить конфигурацию, ключи, workspace, сервисы и Telegram
    Doctor,
    /// Задать один вопрос без сохранения истории
    Ask {
        /// Текст запроса. Если не указан, читается из STDIN.
        #[arg(
            value_name = "PROMPT",
            trailing_var_arg = true,
            allow_hyphen_values = true
        )]
        prompt: Vec<String>,
    },
    /// Интерактивный диалог с сохранением истории
    Chat {
        /// Имя сессии (по умолчанию: default)
        #[arg(short, long, value_name = "NAME")]
        session: Option<String>,
    },
    /// Выполнить задачу одним запросом; --session продолжает сохранённую сессию
    Run {
        /// Имя сохраняемой сессии
        #[arg(short, long, value_name = "NAME")]
        session: Option<String>,
        /// Текст запроса. Если не указан, читается из STDIN.
        #[arg(
            value_name = "PROMPT",
            trailing_var_arg = true,
            allow_hyphen_values = true
        )]
        prompt: Vec<String>,
    },
    /// Запустить Telegram-бота (long polling)
    #[command(alias = "telegram")]
    Bot,
    /// Запустить локальный HTTP API
    #[command(alias = "api")]
    Serve,
    /// Запустить планировщик автоматизаций
    #[command(alias = "jobs")]
    Scheduler,
    /// Запустить всё настроенное: API, планировщик и Telegram-бота
    #[command(alias = "all")]
    Daemon,
    /// Запустить нативное десктопное GUI-приложение Dictator
    #[command(alias = "app")]
    Gui,
    /// Показать версию
    Version,
}

#[derive(Clone)]
struct CliApprover {
    auto: bool,
    interactive: bool,
}

impl CliApprover {
    fn new(auto: bool) -> Self {
        Self {
            auto,
            interactive: std::io::stdin().is_terminal(),
        }
    }
}

#[async_trait]
impl Approver for CliApprover {
    async fn approve(&self, request: &ApprovalRequest) -> ApprovalOutcome {
        if self.auto {
            return ApprovalOutcome::Allow;
        }
        if !self.interactive {
            eprintln!(
                "Инструмент `{}` требует подтверждения, но запуск неинтерактивный — отклонено \
                 (используйте --yes или настройте [security]).",
                request.tool
            );
            return ApprovalOutcome::Deny;
        }
        let tool = request.tool.clone();
        let reason = request.reason.clone();
        let args = serde_json::to_string_pretty(&request.arguments).unwrap_or_default();
        let approved = tokio::task::spawn_blocking(move || {
            eprintln!("\n⚠️  Требуется подтверждение инструмента `{tool}`");
            eprintln!("Причина: {reason}");
            eprintln!("Аргументы:\n{args}");
            eprint!("Разрешить? [y/N]: ");
            let _ = std::io::stderr().flush();
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_err() {
                return false;
            }
            matches!(
                line.trim().to_ascii_lowercase().as_str(),
                "y" | "yes" | "д" | "да"
            )
        })
        .await
        .unwrap_or(false);
        if approved {
            ApprovalOutcome::Allow
        } else {
            ApprovalOutcome::Deny
        }
    }
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    init_tracing(cli.verbose);
    if let Err(err) = run(cli).await {
        eprintln!("Ошибка: {err:#}");
        std::process::exit(1);
    }
}

fn init_tracing(verbose: u8) {
    let default = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(format!("dictator={default},dictator_core={default}")));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .try_init();
}

fn config_path(cli: &Cli) -> PathBuf {
    cli.config
        .clone()
        .unwrap_or_else(paths::default_config_path)
}

fn load_config(cli: &Cli) -> Result<(PathBuf, Config)> {
    let path = config_path(cli);
    let config = Config::load_effective(&path)?;
    Ok((path, config))
}

async fn make_agent(config: Config) -> Result<(Arc<Runtime>, Arc<Agent>)> {
    let runtime = Runtime::load(config)?;
    let agent = Arc::new(Agent::from_runtime(runtime.clone()).await?);
    Ok((runtime, agent))
}

async fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Init { force } => cmd_init(&cli, force),
        Commands::Doctor => cmd_doctor(&cli).await,
        Commands::Ask { ref prompt } => run_one_shot(&cli, prompt, None).await,
        Commands::Chat { ref session } => cmd_chat(&cli, session.clone()).await,
        Commands::Run {
            ref session,
            ref prompt,
        } => {
            let persistence = Some(session.clone());
            run_one_shot(&cli, prompt, persistence).await
        }
        Commands::Bot => {
            let (_, config) = load_config(&cli)?;
            let (runtime, agent) = make_agent(config.clone()).await?;
            bot::run_bot(config, runtime, agent).await
        }
        Commands::Serve => {
            let (_, config) = load_config(&cli)?;
            let (runtime, agent) = make_agent(config).await?;
            api::serve(runtime, agent, None).await
        }
        Commands::Scheduler => cmd_scheduler(&cli).await,
        Commands::Daemon => cmd_daemon(&cli).await,
        Commands::Gui => cmd_gui(&cli),
        Commands::Version => {
            println!("dictator {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

fn cmd_init(cli: &Cli, force: bool) -> Result<()> {
    let path = config_path(cli);
    Config::write_example(&path, force)?;
    // Load only the file, not env overrides: init must succeed even if a
    // half-configured environment is present.
    let config = Config::load(&path)?;

    let data_dir = paths::data_dir();
    std::fs::create_dir_all(&data_dir)
        .with_context(|| format!("не удалось создать каталог {}", data_dir.display()))?;
    let workspace = config.tools.resolved_workspace_dir();
    std::fs::create_dir_all(&workspace)
        .with_context(|| format!("не удалось создать workspace {}", workspace.display()))?;

    println!("Конфиг создан: {}", path.display());
    println!("Каталог данных: {}", data_dir.display());
    println!("Workspace: {}", workspace.display());
    println!();
    println!("Дальше:");
    println!("  1. Задайте ключ API, например: export OPENAI_API_KEY=sk-...");
    println!("  2. Проверьте настройки: dictator doctor");
    println!("  3. Проверьте модель: dictator ask \"Привет! Кто ты?\"");
    println!("  4. Для Telegram: export DICTATOR_TELEGRAM_BOT_TOKEN=... && dictator bot");
    println!("  5. Всё сразу (API + планировщик + Telegram): dictator daemon");
    Ok(())
}

async fn cmd_doctor(cli: &Cli) -> Result<()> {
    let path = config_path(cli);
    let config = Config::load_effective(&path)?;
    let mut issues = 0usize;

    println!("Dictator {}", env!("CARGO_PKG_VERSION"));
    if path.exists() {
        println!("Конфиг: {} (найден)", path.display());
    } else {
        println!(
            "Конфиг: {} (не найден — используются значения по умолчанию; создайте: dictator init)",
            path.display()
        );
    }
    println!("Провайдер: {}", config.provider.as_str());
    println!("Модель: {}", config.model);
    println!("Base URL: {}", config.resolved_base_url());

    if config.provider == Provider::Ollama {
        println!("API-ключ: не требуется для ollama");
    } else if config.provider == Provider::Codex {
        if let Some(source) = config.api_key_source() {
            println!("OpenAI Codex: Responses API ({source})");
        } else if let Some(ver) = dictator_core::llm::codex::detect_codex_cli_version() {
            let oauth = if dictator_core::llm::codex::has_codex_oauth_file() {
                "ChatGPT OAuth найден"
            } else {
                "выполните `codex login`"
            };
            println!("OpenAI Codex: локальный CLI ({ver}, {oauth})");
        } else {
            issues += 1;
            println!(
                "[ОШИБКА] OpenAI Codex не настроен: установите OPENAI_API_KEY или `@openai/codex` + `codex login`"
            );
        }
    } else if let Some(source) = config.api_key_source() {
        println!("API-ключ: задан ({source})");
    } else {
        issues += 1;
        let env_hint = config
            .api_key_env_name()
            .unwrap_or_else(|| "OPENAI_API_KEY".to_string());
        println!("[ОШИБКА] API-ключ не задан: установите {env_hint} или DICTATOR_API_KEY");
    }

    let workspace = config.tools.resolved_workspace_dir();
    if config.tools.enabled {
        match std::fs::create_dir_all(&workspace).and_then(|_| std::fs::canonicalize(&workspace)) {
            Ok(resolved) => println!("Workspace: {}", resolved.display()),
            Err(err) => {
                issues += 1;
                println!(
                    "[ОШИБКА] Workspace {} недоступен: {err}",
                    workspace.display()
                );
            }
        }
        println!(
            "Базовые инструменты: файлы — {}, редактирование — {}, web — {}, shell — {}",
            yes_no(config.tools.files),
            yes_no(config.tools.editing),
            yes_no(config.tools.web),
            yes_no(config.tools.shell)
        );
        if config.tools.shell {
            let probe = dictator_core::sandbox::probe_sandbox(&config.security.sandbox);
            println!("  Песочница shell: {} ({})", probe.backend, probe.detail);
        }
    } else {
        println!("Инструменты: выключены");
    }

    println!("Каталог данных: {}", paths::data_dir().display());
    match config.telegram.token_source() {
        Some(source) => println!("Токен Telegram: задан ({source})"),
        None => println!(
            "Токен Telegram: не задан (нужен для `dictator bot`/`daemon`: {})",
            config.telegram.token_env
        ),
    }
    println!(
        "Автоматизации: {} (тик {} с)",
        yes_no(config.automations.enabled),
        config.automations.tick_secs.max(1)
    );
    let sandbox_probe = dictator_core::sandbox::probe_sandbox(&config.security.sandbox);
    println!(
        "Песочница ОС: {} (поддержка ядра: {}) — {}",
        sandbox_probe.backend,
        if sandbox_probe.supported {
            "да"
        } else {
            "нет"
        },
        sandbox_probe.detail
    );
    if cfg!(unix) {
        println!(
            "IPC-сокет (tdesktop): {} (unix://{}, права 0600)",
            if config.api.ipc_enabled {
                "включён"
            } else {
                "выключен"
            },
            config.api.resolved_ipc_socket(&paths::data_dir()).display()
        );
    }
    println!(
        "API: {} (bind {}, токен: {})",
        yes_no(config.api.enabled),
        config.api.bind,
        if config.api.resolved_token().is_some() {
            "задан"
        } else {
            "не задан"
        }
    );
    println!(
        "MCP: {} (серверов: {})",
        yes_no(config.mcp.enabled),
        config.mcp.servers.len()
    );
    println!(
        "Транскрипция: {} (провайдер: {})",
        yes_no(config.transcription.enabled),
        config.transcription.provider
    );
    if let Some(token) = config.api.resolved_token() {
        if config.api.bind.starts_with("0.0.0.0") || config.api.bind.starts_with("[::]") {
            println!("API: небезопасный bind с токеном — убедитесь, что порт закрыт firewall или за TLS-прокси.");
        }
        let _ = token;
    } else if config.api.enabled {
        println!("API: без токена будет доступен только на loopback-адресе.");
    }

    match PairingManager::load(
        paths::state_file(),
        config.telegram.owner_id,
        config.telegram.pairing_ttl_secs,
    ) {
        Ok(pairing) => {
            if let Some(owner) = pairing.owner_id() {
                println!("Telegram owner_id: {owner}");
            } else if let Some(expires_at) = pairing.expires_at() {
                let now = Utc::now().timestamp();
                if expires_at > now {
                    println!(
                        "Привязка Telegram: ожидает /pair <код> (код ещё действует {} с; он показан при запуске бота)",
                        expires_at - now
                    );
                } else {
                    println!("Привязка Telegram: код истёк — перезапустите `dictator bot`");
                }
            } else {
                println!(
                    "Привязка Telegram: не выполнена — запустите `dictator bot` и отправьте /pair <код>"
                );
            }
        }
        Err(err) => {
            println!("[ПРЕДУПРЕЖДЕНИЕ] Не удалось прочитать состояние Telegram: {err:#}");
        }
    }

    match Runtime::load(config.clone()) {
        Ok(runtime) => {
            println!("Хранилища: {}", runtime.data_dir.display());
            println!(
                "Безопасность: режим {}, полный доступ: {}",
                runtime.policy.mode(),
                yes_no(runtime.policy.full_access())
            );
            if !runtime.skills.list().is_empty() {
                println!("Навыки: {}", runtime.skills.list().len());
            }
            match Agent::from_runtime(runtime).await {
                Ok(agent) => {
                    let names = agent.tools().spec_names();
                    if names.is_empty() {
                        println!("Проверка агента: OK (инструменты выключены)");
                    } else {
                        println!("Проверка агента: OK (инструменты: {})", names.join(", "));
                    }
                }
                Err(err) => {
                    if config.provider == Provider::Ollama
                        || config.api_key_source().is_some()
                        || (config.provider == Provider::Codex
                            && dictator_core::llm::codex::is_codex_cli_available())
                    {
                        issues += 1;
                        println!("[ОШИБКА] Агент не инициализируется: {err:#}");
                    }
                }
            }
        }
        Err(err) => {
            issues += 1;
            println!("[ОШИБКА] Не удалось загрузить runtime: {err:#}");
        }
    }

    if issues > 0 {
        bail!("проверка не пройдена: проблем — {issues}");
    }
    println!("Проверка пройдена.");
    Ok(())
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "включены"
    } else {
        "выключены"
    }
}

fn collect_prompt(words: &[String]) -> Result<String> {
    let joined = words.join(" ");
    if !joined.trim().is_empty() {
        return Ok(joined);
    }
    if std::io::stdin().is_terminal() {
        bail!("пустой запрос: передайте текст аргументом или через STDIN");
    }
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .context("не удалось прочитать STDIN")?;
    let trimmed = buf.trim().to_string();
    if trimmed.is_empty() {
        bail!("пустой запрос: передайте текст аргументом или через STDIN");
    }
    Ok(trimmed)
}

fn session_id(name: Option<&str>) -> Result<String> {
    let name = name.unwrap_or("default").trim();
    if name.is_empty() {
        bail!("имя сессии не может быть пустым");
    }
    Ok(format!("cli:{name}"))
}

async fn run_one_shot(
    cli: &Cli,
    words: &[String],
    persistence: Option<Option<String>>,
) -> Result<()> {
    let prompt = collect_prompt(words)?;
    let (_, config) = load_config(cli)?;
    let (runtime, agent) = make_agent(config).await?;
    let approver = Arc::new(CliApprover::new(cli.yes));

    match persistence {
        None => {
            let mut history = Vec::new();
            let ctx = TurnContext::new(approver);
            let answer = agent.run_with_context(&mut history, &prompt, &ctx).await?;
            println!("{answer}");
        }
        Some(name) => {
            let sid = session_id(name.as_deref())?;
            let sessions_path = runtime.data_dir.join("sessions.json");
            let mut store = SessionStore::load(sessions_path)?;
            let mut history = store
                .get(&sid)
                .map(|session| session.messages.clone())
                .unwrap_or_default();
            let ctx = TurnContext::new(approver).with_session(sid.clone());
            let answer = agent.run_with_context(&mut history, &prompt, &ctx).await?;
            let session = store.session_mut(&sid);
            session.messages = history;
            session.updated_at = Some(Utc::now().to_rfc3339());
            store.save()?;
            println!("{answer}");
        }
    }
    Ok(())
}

const CHAT_HELP: &str = "\
Команды:
  /help              эта справка
  /new, /reset       очистить контекст текущей сессии
  /status            показать настройки, сессию и инструменты
  /security [ask|auto|readonly|full|safe] — режим безопасности
  /memory|/tasks|/automations|/journal|/skills — локальные сервисы
  /exit, /quit       выйти
Всё остальное отправляется агенту.";

async fn cmd_chat(cli: &Cli, session: Option<String>) -> Result<()> {
    let (_, config) = load_config(cli)?;
    let (runtime, agent) = make_agent(config).await?;
    let sid = session_id(session.as_deref())?;
    let mut store = SessionStore::load(runtime.data_dir.join("sessions.json"))?;
    let interactive = std::io::stdin().is_terminal();
    let approver = Arc::new(CliApprover::new(cli.yes));

    if interactive {
        let count = store.message_count(&sid);
        println!(
            "Dictator {} — {} / {}, сессия {sid} (сообщений: {count})",
            env!("CARGO_PKG_VERSION"),
            agent.config().provider.as_str(),
            agent.config().model
        );
        println!("Введите /help для списка команд, /exit для выхода.");
    }

    let mut reader = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    loop {
        if interactive {
            print!("Вы> ");
            std::io::stdout().flush().ok();
        }
        let Some(line) = reader.next_line().await? else {
            break;
        };
        let input = line.trim();
        if input.is_empty() {
            continue;
        }

        if let Some(command) = input.strip_prefix('/') {
            let mut parts = command.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or("").to_ascii_lowercase();
            let arg = parts.next().unwrap_or("").trim();
            match name.as_str() {
                "exit" | "quit" => break,
                "help" => println!("{CHAT_HELP}"),
                "new" | "reset" => {
                    store.reset_session(&sid)?;
                    println!("Контекст сессии очищен.");
                }
                "status" => {
                    let tools = agent.tools().spec_names();
                    println!("Провайдер: {}", agent.config().provider.as_str());
                    println!("Модель: {}", agent.config().model);
                    println!("Сессия: {sid} (сообщений: {})", store.message_count(&sid));
                    println!(
                        "Безопасность: {} (полный доступ: {})",
                        runtime.policy.mode(),
                        if runtime.policy.full_access() {
                            "да"
                        } else {
                            "нет"
                        }
                    );
                    println!(
                        "Инструменты: {}",
                        if tools.is_empty() {
                            "выключены".to_string()
                        } else {
                            tools.join(", ")
                        }
                    );
                    println!("Workspace: {}", runtime.workspace_dir.display());
                }
                "security" | "mode" => {
                    let reply = match arg {
                        "" | "status" => format!(
                            "Режим: {}\nПолный доступ: {}\nВсегда разрешены: {}",
                            runtime.policy.mode(),
                            if runtime.policy.full_access() {
                                "да"
                            } else {
                                "нет"
                            },
                            if runtime.policy.auto_approve_tools().is_empty() {
                                "—".to_string()
                            } else {
                                runtime.policy.auto_approve_tools().join(", ")
                            }
                        ),
                        "ask" | "auto" | "readonly" => {
                            runtime.policy.set_mode(arg)?;
                            format!("Режим безопасности: {}", runtime.policy.mode())
                        }
                        "full" | "full on" => {
                            runtime.policy.set_full_access(true)?;
                            "Полный доступ включён.".to_string()
                        }
                        "safe" | "full off" => {
                            runtime.policy.set_full_access(false)?;
                            "Полный доступ выключен.".to_string()
                        }
                        _ => "Использование: /security [ask|auto|readonly|full|safe]".to_string(),
                    };
                    println!("{reply}");
                }
                "allow" | "revoke" => {
                    if arg.is_empty() {
                        println!("Использование: /{name} <инструмент>");
                    } else if name == "allow" {
                        runtime.policy.allow_tool_always(arg)?;
                        println!("Инструмент `{arg}` теперь всегда разрешён.");
                    } else {
                        runtime.policy.revoke_always_allow(arg)?;
                        println!("Инструмент `{arg}` снова требует подтверждения.");
                    }
                }
                "memory" | "tasks" | "automations" | "journal" | "skills" => {
                    println!("{}", quick_local_command(&runtime, &name, arg));
                }
                other => println!("Неизвестная команда /{other}. Список команд: /help"),
            }
            continue;
        }

        let mut history = store
            .get(&sid)
            .map(|session| session.messages.clone())
            .unwrap_or_default();
        let ctx = TurnContext::new(approver.clone()).with_session(sid.clone());
        match agent.run_with_context(&mut history, input, &ctx).await {
            Ok(answer) => {
                let session = store.session_mut(&sid);
                session.messages = history;
                session.updated_at = Some(Utc::now().to_rfc3339());
                if let Err(err) = store.save() {
                    eprintln!("Не удалось сохранить историю: {err:#}");
                }
                println!("{answer}");
                if interactive {
                    println!();
                }
            }
            Err(err) => {
                eprintln!("Ошибка: {err:#}");
            }
        }
    }
    if interactive {
        println!();
    }
    Ok(())
}

fn quick_local_command(runtime: &Runtime, command: &str, arg: &str) -> String {
    match command {
        "memory" => {
            let items = if arg.is_empty() {
                runtime.memory.list(20)
            } else {
                runtime.memory.search(arg, 10)
            };
            if items.is_empty() {
                "Память пуста.".into()
            } else {
                items
                    .into_iter()
                    .map(|item| format!("• {}: {}", item.id, item.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "tasks" => {
            let tasks = runtime.tasks.list(None);
            if tasks.is_empty() {
                "Задач нет.".into()
            } else {
                tasks
                    .into_iter()
                    .map(|task| {
                        format!(
                            "• [{}] {} — {} (приоритет {}, срок: {})",
                            task.status,
                            task.id,
                            task.title,
                            task.priority,
                            task.due.as_deref().unwrap_or("—")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "automations" => {
            let items = runtime.automations.list();
            if items.is_empty() {
                "Автоматизаций нет.".into()
            } else {
                items
                    .into_iter()
                    .map(|item| {
                        format!(
                            "• {} — {} ({}, {})",
                            item.id,
                            item.name,
                            item.schedule.describe(),
                            if item.enabled { "вкл" } else { "выкл" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "journal" => {
            let limit = arg.parse::<usize>().unwrap_or(10).clamp(1, 50);
            match runtime.journal.tail(limit) {
                Ok(entries) if entries.is_empty() => "Журнал пуст.".into(),
                Ok(entries) => truncate_output(
                    &serde_json::to_string_pretty(&entries).unwrap_or_default(),
                    3500,
                ),
                Err(err) => format!("Ошибка чтения журнала: {err:#}"),
            }
        }
        "skills" => {
            let skills = runtime.skills.list();
            if skills.is_empty() {
                "Навыки не найдены.".into()
            } else {
                skills
                    .into_iter()
                    .map(|skill| {
                        if skill.description.is_empty() {
                            format!("• {}", skill.name)
                        } else {
                            format!("• {} — {}", skill.name, skill.description)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        _ => String::new(),
    }
}

fn truncate_output(text: &str, limit: usize) -> String {
    dictator_core::text::truncate_bytes(text, limit)
}

async fn cmd_scheduler(cli: &Cli) -> Result<()> {
    let (_, config) = load_config(cli)?;
    let runtime = Runtime::load(config)?;
    let shutdown = CancellationToken::new();
    {
        let shutdown = shutdown.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                shutdown.cancel();
            }
        });
    }
    println!("Планировщик запущен. Нажмите Ctrl+C для остановки.");
    scheduler::run_loop(runtime, shutdown).await
}

async fn cmd_daemon(cli: &Cli) -> Result<()> {
    let (_, config) = load_config(cli)?;
    let (runtime, agent) = make_agent(config.clone()).await?;
    let shutdown = CancellationToken::new();
    let mut handles = Vec::new();

    if config.automations.enabled {
        let runtime = runtime.clone();
        let agent = agent.clone();
        let token = shutdown.clone();
        handles.push(tokio::spawn(async move {
            if let Err(err) = scheduler::run_loop_with_agent(runtime, agent, token).await {
                tracing::error!("scheduler stopped: {err:#}");
            }
        }));
        println!(
            "Планировщик: запущен (тик {} с)",
            config.automations.tick_secs.max(1)
        );
    } else {
        println!("Планировщик: выключен ([automations].enabled=false)");
    }

    if config.api.enabled {
        let runtime = runtime.clone();
        let agent = agent.clone();
        let token = shutdown.clone();
        handles.push(tokio::spawn(async move {
            if let Err(err) = api::serve(runtime, agent, Some(token)).await {
                api::log_api_error(err);
            }
        }));
    } else {
        println!("API: выключен ([api].enabled=false)");
    }

    if config.telegram.resolved_token().is_some() {
        println!("Telegram-бот: запуск...");
        let bot_result = bot::run_bot(config, runtime, agent).await;
        shutdown.cancel();
        for handle in handles {
            let _ = handle.await;
        }
        bot_result?;
    } else {
        println!(
            "Telegram-бот: токен не задан, пропускаю. Работают API/планировщик; Ctrl+C для остановки."
        );
        let _ = tokio::signal::ctrl_c().await;
        shutdown.cancel();
        for handle in handles {
            let _ = handle.await;
        }
    }
    Ok(())
}

fn cmd_gui(cli: &Cli) -> Result<()> {
    let exe_name = if cfg!(windows) {
        "dictator-gui.exe"
    } else {
        "dictator-gui"
    };
    let candidate = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join(exe_name)))
        .filter(|p| p.is_file());
    let program = candidate.unwrap_or_else(|| PathBuf::from(exe_name));
    let mut cmd = std::process::Command::new(&program);
    if let Some(cfg) = &cli.config {
        cmd.arg("--config").arg(cfg);
    }
    cmd.spawn().with_context(|| {
        format!(
            "не удалось запустить `{}` — убедитесь, что бинарник `dictator-gui` собран и доступен",
            program.display()
        )
    })?;
    Ok(())
}
