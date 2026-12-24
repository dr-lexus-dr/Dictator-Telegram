use anyhow::{anyhow, Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use dictator_core::automations::format_ts;
use dictator_core::paths;
use dictator_core::session::SessionStore;
use dictator_core::telegram::{
    CallbackQuery, ClaimResult, PairingManager, TelegramApi, TgAttachment, TgMessage,
};
use dictator_core::transcribe::transcribe_file;
use dictator_core::{
    text::truncate_bytes, Agent, ApprovalOutcome, ApprovalRequest, Approver, Config, Runtime,
    TurnContext,
};
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::sync::{oneshot, Mutex as AsyncMutex};
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, info, warn};

const APPROVAL_TIMEOUT_SECS: u64 = 180;
const MAX_MEDIA_BYTES: u64 = 50 * 1024 * 1024;

struct Shared {
    api: Arc<TelegramApi>,
    agent: Arc<Agent>,
    runtime: Arc<Runtime>,
    pairing: AsyncMutex<PairingManager>,
    sessions: AsyncMutex<SessionStore>,
    allow_groups: bool,
    chat_locks: AsyncMutex<HashMap<i64, Arc<AsyncMutex<()>>>>,
    running: Arc<StdMutex<HashMap<i64, (u64, CancellationToken)>>>,
    pending_approvals: Arc<StdMutex<HashMap<String, oneshot::Sender<bool>>>>,
    next_task_id: AtomicU64,
}

/// Removes a chat's running marker when the task exits, even on cancellation.
struct RunningGuard {
    running: Arc<StdMutex<HashMap<i64, (u64, CancellationToken)>>>,
    chat_id: i64,
    task_id: u64,
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        let mut map = self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if map
            .get(&self.chat_id)
            .map(|(id, _)| *id == self.task_id)
            .unwrap_or(false)
        {
            map.remove(&self.chat_id);
        }
    }
}

struct PendingGuard {
    pending: Arc<StdMutex<HashMap<String, oneshot::Sender<bool>>>>,
    id: String,
}

impl Drop for PendingGuard {
    fn drop(&mut self) {
        let mut map = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(&self.id);
    }
}

/// Sends an inline-keyboard approval request to the originating chat and waits
/// for the paired owner to press approve/deny.
struct TelegramApprover {
    api: Arc<TelegramApi>,
    chat_id: i64,
    reply_to: Option<i64>,
    pending: Arc<StdMutex<HashMap<String, oneshot::Sender<bool>>>>,
    timeout: Duration,
}

#[async_trait]
impl Approver for TelegramApprover {
    async fn approve(&self, request: &ApprovalRequest) -> ApprovalOutcome {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let (tx, rx) = oneshot::channel();
        {
            let mut map = self
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            map.insert(id.clone(), tx);
        }
        let _guard = PendingGuard {
            pending: self.pending.clone(),
            id: id.clone(),
        };

        let args = serde_json::to_string_pretty(&request.arguments).unwrap_or_default();
        let args = truncate_bytes(&args, 1800);
        let text = format!(
            "⚠️ Требуется подтверждение инструмента\n\n\
             Инструмент: {}\n\
             Причина: {}\n\
             Аргументы:\n{}",
            request.tool, request.reason, args
        );
        let markup = json!({
            "inline_keyboard": [[
                {"text": "✅ Разрешить", "callback_data": format!("approve:{id}")},
                {"text": "❌ Отклонить", "callback_data": format!("deny:{id}")}
            ]]
        });
        let message = match self
            .api
            .send_message_markup(self.chat_id, &text, self.reply_to, markup)
            .await
        {
            Ok(message) => message,
            Err(err) => {
                warn!("failed to send Telegram approval request: {err:#}");
                return ApprovalOutcome::Deny;
            }
        };

        let result = tokio::time::timeout(self.timeout, rx).await;
        let _ = self
            .api
            .edit_message_reply_markup(self.chat_id, message.message_id)
            .await;
        match result {
            Ok(Ok(true)) => ApprovalOutcome::Allow,
            Ok(Ok(false)) => ApprovalOutcome::Deny,
            Ok(Err(_)) => ApprovalOutcome::Deny,
            Err(_) => {
                let _ = self
                    .api
                    .send_message(
                        self.chat_id,
                        "⌛ Время ожидания подтверждения истекло — действие отклонено.",
                        Some(message.message_id),
                    )
                    .await;
                ApprovalOutcome::Deny
            }
        }
    }
}

pub async fn run_bot(config: Config, runtime: Arc<Runtime>, agent: Arc<Agent>) -> Result<()> {
    let shutdown = CancellationToken::new();
    {
        let shutdown = shutdown.clone();
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                shutdown.cancel();
            }
        });
    }
    run_bot_with_shutdown(config, runtime, agent, shutdown).await
}

pub async fn run_bot_with_shutdown(
    config: Config,
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    shutdown: CancellationToken,
) -> Result<()> {
    let token = config.telegram.resolved_token().ok_or_else(|| {
        anyhow!(
            "Telegram token is not set: export {} or set [telegram].bot_token",
            config.telegram.token_env
        )
    })?;
    let api = Arc::new(
        TelegramApi::new(token, config.telegram.api_base())
            .context("failed to initialize Telegram API client")?,
    );
    let me = api
        .get_me()
        .await
        .context("Telegram rejected the bot token (getMe failed)")?;

    let state_path = paths::state_file();
    let mut pairing = PairingManager::load(
        state_path,
        config.telegram.owner_id,
        config.telegram.pairing_ttl_secs,
    )?;
    if config.telegram.owner_id.is_some() {
        // Persist configured owner so the state file matches reality.
        pairing.save()?;
    }

    let now = Utc::now().timestamp();
    if let Some(owner) = pairing.owner_id() {
        println!("Telegram owner_id: {owner}");
    } else {
        let active = pairing.pairing_code().is_some()
            && pairing
                .expires_at()
                .map(|expires| expires > now)
                .unwrap_or(false);
        let code = if active {
            pairing
                .pairing_code()
                .map(ToOwned::to_owned)
                .unwrap_or_default()
        } else {
            pairing.start_pairing(now)?
        };
        println!("Владелец Telegram ещё не привязан.");
        println!("Отправьте боту в личные сообщения: /pair {code}");
        println!(
            "Код действует {} секунд.",
            config.telegram.pairing_ttl_secs.max(1)
        );
    }

    let sessions = SessionStore::load(paths::sessions_file())?;
    let shared = Arc::new(Shared {
        api: api.clone(),
        agent,
        runtime,
        pairing: AsyncMutex::new(pairing),
        sessions: AsyncMutex::new(sessions),
        allow_groups: config.telegram.allow_groups,
        chat_locks: AsyncMutex::new(HashMap::new()),
        running: Arc::new(StdMutex::new(HashMap::new())),
        pending_approvals: Arc::new(StdMutex::new(HashMap::new())),
        next_task_id: AtomicU64::new(1),
    });

    let username = me
        .username
        .as_deref()
        .map(|name| format!("@{name}"))
        .unwrap_or_else(|| format!("id {}", me.id));
    println!(
        "Бот запущен: {username}. Модель: {} / {}. Нажмите Ctrl+C для остановки.",
        shared.agent.config().provider.as_str(),
        shared.agent.config().model
    );

    let poll_timeout = config.telegram.poll_timeout_secs.min(50);
    let mut offset: Option<i64> = None;
    let mut backoff = Duration::from_secs(1);

    loop {
        if shutdown.is_cancelled() {
            break;
        }
        let updates = tokio::select! {
            _ = shutdown.cancelled() => break,
            result = api.get_updates(offset, poll_timeout) => result,
        };

        match updates {
            Ok(updates) => {
                backoff = Duration::from_secs(1);
                for update in updates {
                    offset = Some(update.update_id + 1);
                    if let Some(callback) = update.callback_query {
                        if let Err(err) = handle_callback(&shared, callback).await {
                            warn!("failed to handle callback {}: {err:#}", update.update_id);
                        }
                    }
                    if let Some(message) = update.message {
                        if let Err(err) = handle_message(&shared, message, &shutdown).await {
                            warn!("failed to handle update {}: {err:#}", update.update_id);
                        }
                    }
                }
            }
            Err(err) => {
                if shutdown.is_cancelled() {
                    break;
                }
                warn!("Telegram polling error: {err:#}");
                tokio::select! {
                    _ = shutdown.cancelled() => break,
                    _ = tokio::time::sleep(backoff) => {}
                }
                backoff = (backoff * 2).min(Duration::from_secs(30));
            }
        }
    }

    // Stop in-flight requests. Spawned tasks exit when the runtime drops.
    {
        let map = shared
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (_, token) in map.values() {
            token.cancel();
        }
    }
    println!("Бот остановлен.");
    Ok(())
}

async fn handle_callback(shared: &Arc<Shared>, callback: CallbackQuery) -> Result<()> {
    let is_owner = {
        let pairing = shared.pairing.lock().await;
        pairing.is_owner(callback.from.id)
    };
    if !is_owner {
        let _ = shared
            .api
            .answer_callback_query(&callback.id, Some("Нет доступа"))
            .await;
        return Ok(());
    }
    let Some(data) = callback.data.as_deref() else {
        let _ = shared
            .api
            .answer_callback_query(&callback.id, Some("Пустые данные"))
            .await;
        return Ok(());
    };
    let Some((action, id)) = data.split_once(':') else {
        let _ = shared
            .api
            .answer_callback_query(&callback.id, Some("Неизвестное действие"))
            .await;
        return Ok(());
    };
    let decision = match action {
        "approve" => true,
        "deny" => false,
        _ => {
            let _ = shared
                .api
                .answer_callback_query(&callback.id, Some("Неизвестное действие"))
                .await;
            return Ok(());
        }
    };
    let sender = {
        let mut map = shared
            .pending_approvals
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.remove(id)
    };
    if let Some(sender) = sender {
        let _ = sender.send(decision);
        let text = if decision {
            "Разрешено"
        } else {
            "Отклонено"
        };
        let _ = shared
            .api
            .answer_callback_query(&callback.id, Some(text))
            .await;
    } else {
        let _ = shared
            .api
            .answer_callback_query(&callback.id, Some("Запрос уже неактуален"))
            .await;
    }
    Ok(())
}

async fn handle_message(
    shared: &Arc<Shared>,
    msg: TgMessage,
    shutdown: &CancellationToken,
) -> Result<()> {
    if msg
        .from
        .as_ref()
        .and_then(|user| user.is_bot)
        .unwrap_or(false)
    {
        return Ok(());
    }
    let is_private = msg.is_private();
    if !is_private && !shared.allow_groups {
        return Ok(());
    }
    let Some(user_id) = msg.user_id() else {
        return Ok(());
    };

    let attachment = msg.attachment();
    let text = msg.prompt_text().map(ToOwned::to_owned);
    let parsed = if attachment.is_none() {
        text.as_deref().and_then(parse_command)
    } else {
        None
    };
    let is_owner = {
        let pairing = shared.pairing.lock().await;
        pairing.is_owner(user_id)
    };

    if !is_owner {
        // Strangers are ignored except for the pairing command in a private chat.
        if is_private {
            if let Some((command, arg)) = parsed.as_ref() {
                if command == "pair" {
                    handle_pair(shared, &msg, user_id, arg).await?;
                }
            }
        }
        return Ok(());
    }

    if let Some((command, arg)) = parsed {
        // Commands that manage the active turn must not wait on the chat lock.
        match command.as_str() {
            "stop" => {
                let cancelled = cancel_chat(shared, msg.chat_id());
                let reply = if cancelled {
                    "Останавливаю текущий запрос…"
                } else {
                    "Сейчас нет активного запроса."
                };
                send(shared, msg.chat_id(), reply, Some(msg.message_id)).await;
                return Ok(());
            }
            "new" | "reset" => {
                cancel_chat(shared, msg.chat_id());
                let lock = chat_lock(shared, msg.chat_id()).await;
                let _guard = lock.lock().await;
                let session_id = session_id(&msg, user_id);
                shared.sessions.lock().await.reset_session(&session_id)?;
                send(
                    shared,
                    msg.chat_id(),
                    "Контекст диалога очищен. Начинаем с чистого листа.",
                    Some(msg.message_id),
                )
                .await;
                return Ok(());
            }
            _ => {}
        }
        if handle_command(shared, &msg, &command, &arg).await? {
            return Ok(());
        }
        send(
            shared,
            msg.chat_id(),
            &format!("Неизвестная команда /{command}. Список команд: /help"),
            Some(msg.message_id),
        )
        .await;
        return Ok(());
    }

    if text.is_none() && attachment.is_none() {
        if is_private {
            send(
                shared,
                msg.chat_id(),
                "Поддерживаются текст, голосовые/аудио, документы, фото и видео.",
                Some(msg.message_id),
            )
            .await;
        }
        return Ok(());
    }

    let task_id = shared.next_task_id.fetch_add(1, Ordering::Relaxed);
    let cancel = shutdown.child_token();
    let session_id = session_id(&msg, user_id);
    let shared = shared.clone();
    let input = TurnInput {
        msg,
        text,
        attachment,
        session_id,
    };
    tokio::spawn(async move {
        run_turn(shared, input, cancel, task_id).await;
    });
    Ok(())
}

struct TurnInput {
    msg: TgMessage,
    text: Option<String>,
    attachment: Option<TgAttachment>,
    session_id: String,
}

async fn handle_command(
    shared: &Arc<Shared>,
    msg: &TgMessage,
    command: &str,
    arg: &str,
) -> Result<bool> {
    let arg = arg.trim();
    let runtime = &shared.runtime;
    let reply = match command {
        "start" | "help" => help_text(shared),
        "pair" => {
            "Бот уже привязан к владельцу. Для новой привязки удалите state.json и перезапустите бота."
                .to_string()
        }
        "status" => status_text(shared, msg, msg.user_id().unwrap_or(msg.chat_id())).await,
        "tools" => tool_names(shared),
        "security" => {
            if arg.is_empty() || arg == "status" {
                security_text(shared)
            } else if matches!(arg, "ask" | "auto" | "readonly") {
                runtime.policy.set_mode(arg)?;
                format!("Режим безопасности: {}", runtime.policy.mode())
            } else if arg == "full" || arg == "full on" {
                runtime.policy.set_full_access(true)?;
                "Полный доступ включён.".to_string()
            } else if arg == "safe" || arg == "full off" {
                runtime.policy.set_full_access(false)?;
                "Полный доступ выключен.".to_string()
            } else {
                "Использование: /security [ask|auto|readonly|full|safe]".to_string()
            }
        }
        "mode" => match arg {
            "ask" | "auto" | "readonly" => {
                runtime.policy.set_mode(arg)?;
                format!("Режим безопасности: {}", runtime.policy.mode())
            }
            _ => "Использование: /mode ask|auto|readonly".to_string(),
        },
        "full" => match arg {
            "on" | "true" | "1" => {
                runtime.policy.set_full_access(true)?;
                "Полный доступ включён.".to_string()
            }
            "off" | "false" | "0" => {
                runtime.policy.set_full_access(false)?;
                "Полный доступ выключен.".to_string()
            }
            _ => "Использование: /full on|off".to_string(),
        },
        "allow" => {
            if arg.is_empty() {
                "Использование: /allow <инструмент>".to_string()
            } else {
                runtime.policy.allow_tool_always(arg)?;
                format!("Инструмент `{arg}` теперь всегда разрешён.")
            }
        }
        "revoke" => {
            if arg.is_empty() {
                "Использование: /revoke <инструмент>".to_string()
            } else {
                runtime.policy.revoke_always_allow(arg)?;
                format!("Инструмент `{arg}` снова требует подтверждения.")
            }
        }
        "memory" => memory_command(shared, arg).await?,
        "tasks" | "task" | "task_add" => tasks_command(shared, command, arg).await?,
        "task_done" | "task_complete" => {
            if arg.is_empty() {
                "Использование: /task_done <id>".to_string()
            } else {
                let task = runtime.tasks.complete(arg)?;
                format!("Задача выполнена: {} — {}", task.id, task.title)
            }
        }
        "agents" => {
            let profiles = runtime.agents.list();
            if profiles.is_empty() {
                "Профили субагентов не созданы.".to_string()
            } else {
                profiles
                    .iter()
                    .map(|profile| {
                        if profile.description.is_empty() {
                            format!("• {} ({})", profile.name, profile.model.as_deref().unwrap_or("модель по умолчанию"))
                        } else {
                            format!("• {} — {}", profile.name, profile.description)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "automations" | "jobs" => automations_command(shared, arg).await?,
        "journal" => {
            let limit = arg.parse::<usize>().unwrap_or(10).clamp(1, 50);
            let entries = runtime.journal.tail(limit)?;
            if entries.is_empty() {
                "Журнал пуст.".to_string()
            } else {
                truncate_bytes(
                    &serde_json::to_string_pretty(&entries).unwrap_or_default(),
                    3500,
                )
            }
        }
        "skills" => {
            let skills = runtime.skills.list();
            if skills.is_empty() {
                "Навыки не найдены.".to_string()
            } else {
                skills
                    .iter()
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
        "secrets" => {
            let names = runtime.secrets.list();
            if names.is_empty() {
                "Секреты не сохранены.".to_string()
            } else {
                format!("Сохранённые секреты (значения скрыты): {}", names.join(", "))
            }
        }
        _ => return Ok(false),
    };
    send(shared, msg.chat_id(), &reply, Some(msg.message_id)).await;
    Ok(true)
}

async fn memory_command(shared: &Arc<Shared>, arg: &str) -> Result<String> {
    let runtime = &shared.runtime;
    let mut parts = arg.splitn(2, char::is_whitespace);
    let sub = parts.next().unwrap_or("").to_ascii_lowercase();
    let rest = parts.next().unwrap_or("").trim();
    Ok(match sub.as_str() {
        "" | "list" => {
            let items = runtime.memory.list(20);
            if items.is_empty() {
                "Память пуста.".to_string()
            } else {
                items
                    .into_iter()
                    .map(|item| format!("• {}: {}", item.id, item.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "add" => {
            if rest.is_empty() {
                "Использование: /memory add <текст>".to_string()
            } else {
                let item = runtime.memory.add(rest, &[])?;
                format!("Запомнил: {}", item.text)
            }
        }
        "search" => {
            if rest.is_empty() {
                "Использование: /memory search <запрос>".to_string()
            } else {
                let items = runtime.memory.search(rest, 10);
                if items.is_empty() {
                    "Ничего не найдено.".to_string()
                } else {
                    items
                        .into_iter()
                        .map(|item| format!("• {}: {}", item.id, item.text))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            }
        }
        "delete" | "del" => {
            if rest.is_empty() {
                "Использование: /memory delete <id>".to_string()
            } else if runtime.memory.delete(rest)? {
                format!("Удалено: {rest}")
            } else {
                format!("Запись {rest} не найдена.")
            }
        }
        "clear" => {
            let count = runtime.memory.clear()?;
            format!("Очищено записей памяти: {count}")
        }
        _ => "Использование: /memory [list|add <текст>|search <запрос>|delete <id>|clear]"
            .to_string(),
    })
}

async fn tasks_command(shared: &Arc<Shared>, command: &str, arg: &str) -> Result<String> {
    let runtime = &shared.runtime;
    if command == "task_add" {
        if arg.is_empty() {
            return Ok("Использование: /task_add <название>".to_string());
        }
        let task = runtime.tasks.add(arg, "", None, None)?;
        return Ok(format!("Задача создана: {} — {}", task.id, task.title));
    }
    if let Some(title) = arg.strip_prefix("add ") {
        let task = runtime.tasks.add(title.trim(), "", None, None)?;
        return Ok(format!("Задача создана: {} — {}", task.id, task.title));
    }
    if let Some(id) = arg
        .strip_prefix("done ")
        .or_else(|| arg.strip_prefix("complete "))
    {
        let task = runtime.tasks.complete(id.trim())?;
        return Ok(format!("Задача выполнена: {} — {}", task.id, task.title));
    }
    if let Some(id) = arg
        .strip_prefix("delete ")
        .or_else(|| arg.strip_prefix("del "))
    {
        let removed = runtime.tasks.delete(id.trim())?;
        return Ok(if removed {
            format!("Задача {} удалена.", id.trim())
        } else {
            format!("Задача {} не найдена.", id.trim())
        });
    }
    let tasks = runtime.tasks.list(None);
    if tasks.is_empty() {
        Ok("Задач нет.".to_string())
    } else {
        Ok(tasks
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
            .join("\n"))
    }
}

async fn automations_command(shared: &Arc<Shared>, arg: &str) -> Result<String> {
    let store = &shared.runtime.automations;
    if let Some(id) = arg
        .strip_prefix("delete ")
        .or_else(|| arg.strip_prefix("del "))
    {
        let removed = store.delete(id.trim())?;
        return Ok(if removed {
            format!("Автоматизация {} удалена.", id.trim())
        } else {
            format!("Автоматизация {} не найдена.", id.trim())
        });
    }
    if let Some(id) = arg.strip_prefix("enable ") {
        let item = store.set_enabled(id.trim(), true)?;
        return Ok(format!("Автоматизация {} включена.", item.id));
    }
    if let Some(id) = arg.strip_prefix("disable ") {
        let item = store.set_enabled(id.trim(), false)?;
        return Ok(format!("Автоматизация {} выключена.", item.id));
    }
    let items = store.list();
    if items.is_empty() {
        Ok("Автоматизаций нет.".to_string())
    } else {
        Ok(items
            .into_iter()
            .map(|item| {
                let next = item
                    .next_run_at
                    .map(format_ts)
                    .unwrap_or_else(|| "—".into());
                format!(
                    "• {} — {} ({}, {}, след. запуск: {})",
                    item.id,
                    item.name,
                    item.schedule.describe(),
                    if item.enabled { "вкл" } else { "выкл" },
                    next
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

async fn handle_pair(
    shared: &Arc<Shared>,
    msg: &TgMessage,
    user_id: i64,
    code: &str,
) -> Result<()> {
    if code.trim().is_empty() {
        send(
            shared,
            msg.chat_id(),
            "Использование: /pair КОД (код показан в консоли бота).",
            Some(msg.message_id),
        )
        .await;
        return Ok(());
    }
    let now = Utc::now().timestamp();
    let result = {
        let mut pairing = shared.pairing.lock().await;
        pairing.claim(user_id, code, now)?
    };
    let reply = match result {
        ClaimResult::Claimed => {
            info!(user_id, "Telegram owner paired successfully");
            "Готово! Бот привязан к вашему аккаунту.\nОтправьте /help или просто напишите сообщение."
        }
        ClaimResult::AlreadyPaired => "Бот уже привязан к владельцу.",
        ClaimResult::NotPairing => {
            "Сейчас нет активного кода привязки. Перезапустите бота, чтобы получить новый код."
        }
        ClaimResult::InvalidCode => "Неверный код. Проверьте код в консоли, где запущен бот.",
        ClaimResult::Expired => "Код истёк. Перезапустите бота, чтобы получить новый код привязки.",
    };
    send(shared, msg.chat_id(), reply, Some(msg.message_id)).await;
    Ok(())
}

async fn download_attachment(shared: &Arc<Shared>, attachment: &TgAttachment) -> Result<PathBuf> {
    if attachment
        .file_size
        .map(|size| size > MAX_MEDIA_BYTES)
        .unwrap_or(false)
    {
        anyhow::bail!(
            "файл слишком большой (максимум {} МБ)",
            MAX_MEDIA_BYTES / 1024 / 1024
        );
    }
    let file = shared
        .api
        .get_file(&attachment.file_id)
        .await
        .context("Telegram не выдал файл (getFile)")?;
    if file
        .file_size
        .map(|size| size > MAX_MEDIA_BYTES)
        .unwrap_or(false)
    {
        anyhow::bail!(
            "файл слишком большой (максимум {} МБ)",
            MAX_MEDIA_BYTES / 1024 / 1024
        );
    }
    let file_path = file
        .file_path
        .as_deref()
        .context("Telegram не вернул file_path")?;
    let bytes = shared
        .api
        .download_file(file_path)
        .await
        .context("не удалось скачать файл из Telegram")?;
    if bytes.len() as u64 > MAX_MEDIA_BYTES {
        anyhow::bail!(
            "файл слишком большой (максимум {} МБ)",
            MAX_MEDIA_BYTES / 1024 / 1024
        );
    }
    let media_dir = shared.runtime.workspace_dir.join("media");
    tokio::fs::create_dir_all(&media_dir)
        .await
        .context("не удалось создать каталог media в workspace")?;
    let file_name = media_file_name(attachment, Some(file_path));
    let path = media_dir.join(file_name);
    tokio::fs::write(&path, &bytes)
        .await
        .with_context(|| format!("не удалось сохранить {}", path.display()))?;
    debug!(
        path = %path.display(),
        size = bytes.len(),
        kind = attachment.kind,
        "saved Telegram attachment"
    );
    Ok(path)
}

fn media_file_name(attachment: &TgAttachment, file_path: Option<&str>) -> String {
    let original = attachment
        .file_name
        .as_deref()
        .or_else(|| file_path.and_then(|path| path.rsplit('/').next()));
    let ext = original
        .and_then(|name| name.rsplit_once('.').map(|(_, ext)| ext))
        .map(|ext| {
            ext.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(8)
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|ext| !ext.is_empty())
        .unwrap_or_else(|| attachment.extension().to_string());
    let stem = original
        .and_then(|name| name.rsplit_once('.').map(|(stem, _)| stem).or(Some(name)))
        .map(|stem| {
            stem.chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .take(48)
                .collect::<String>()
        })
        .map(|stem| stem.trim_matches('_').to_string())
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| attachment.kind.to_string());
    let prefix = &uuid::Uuid::new_v4().simple().to_string()[..12];
    format!("{prefix}-{stem}.{ext}")
}

async fn prepare_prompt(shared: &Arc<Shared>, input: &TurnInput) -> Result<String> {
    let Some(attachment) = &input.attachment else {
        return Ok(input.text.clone().unwrap_or_default());
    };
    let caption = input
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let path = download_attachment(shared, attachment).await?;
    let relative = path
        .strip_prefix(&shared.runtime.workspace_dir)
        .unwrap_or(&path)
        .display()
        .to_string();
    if attachment.is_audio() {
        let config = &shared.runtime.config;
        if !config.transcription.enabled {
            anyhow::bail!("распознавание аудио выключено в [transcription]");
        }
        let transcript = transcribe_file(&config.transcription, config.resolved_api_key(), &path)
            .await
            .context("не удалось расшифровать аудио")?;
        let transcript = transcript.trim();
        if transcript.is_empty() {
            anyhow::bail!("расшифровка аудио пуста");
        }
        return Ok(match caption {
            Some(caption) => format!(
                "{caption}\n\n[Расшифровка аудио/голосового, файл {relative}]:\n{transcript}"
            ),
            None => format!("[Расшифровка аудио/голосового, файл {relative}]:\n{transcript}"),
        });
    }
    let mime = attachment
        .mime_type
        .as_deref()
        .unwrap_or_else(|| attachment.default_mime());
    let note = format!(
        "[Пользователь приложил файл: {relative} ({mime}). Файл сохранён в workspace; его можно обработать доступными инструментами.]"
    );
    Ok(match caption {
        Some(caption) => format!("{caption}\n\n{note}"),
        None => note,
    })
}

async fn run_turn(shared: Arc<Shared>, input: TurnInput, cancel: CancellationToken, task_id: u64) {
    let chat_id = input.msg.chat_id();
    let lock = chat_lock(&shared, chat_id).await;
    let _chat_guard = lock.lock().await;
    if cancel.is_cancelled() {
        return;
    }

    shared
        .running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(chat_id, (task_id, cancel.clone()));
    let _running_guard = RunningGuard {
        running: shared.running.clone(),
        chat_id,
        task_id,
    };

    let typing = {
        let api = shared.api.clone();
        tokio::spawn(async move {
            loop {
                if api.send_chat_action(chat_id, "typing").await.is_err() {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(4)).await;
            }
        })
    };

    let prompt = match prepare_prompt(&shared, &input).await {
        Ok(prompt) => prompt,
        Err(err) => {
            typing.abort();
            warn!(chat_id, "failed to prepare Telegram attachment: {err:#}");
            let text = truncate_bytes(&format!("Не удалось обработать вложение: {err:#}"), 2500);
            send(&shared, chat_id, &text, Some(input.msg.message_id)).await;
            return;
        }
    };
    if prompt.trim().is_empty() {
        typing.abort();
        return;
    }

    let mut history = {
        let store = shared.sessions.lock().await;
        store
            .get(&input.session_id)
            .map(|session| session.messages.clone())
            .unwrap_or_default()
    };
    let approver = Arc::new(TelegramApprover {
        api: shared.api.clone(),
        chat_id,
        reply_to: Some(input.msg.message_id),
        pending: shared.pending_approvals.clone(),
        timeout: Duration::from_secs(APPROVAL_TIMEOUT_SECS),
    });
    let ctx = TurnContext::new(approver)
        .with_cancel(cancel.clone())
        .with_session(input.session_id.clone());

    let outcome = tokio::select! {
        _ = cancel.cancelled() => None,
        result = shared.agent.run_with_context(&mut history, &prompt, &ctx) => Some(result),
    };
    typing.abort();

    let Some(result) = outcome else {
        info!(chat_id, "request cancelled");
        send(
            &shared,
            chat_id,
            "Запрос остановлен.",
            Some(input.msg.message_id),
        )
        .await;
        return;
    };
    if cancel.is_cancelled() {
        return;
    }

    match result {
        Ok(answer) => {
            let save_result = {
                let mut store = shared.sessions.lock().await;
                let session = store.session_mut(&input.session_id);
                session.messages = history;
                session.updated_at = Some(Utc::now().to_rfc3339());
                store.save()
            };
            if let Err(err) = save_result {
                error!("failed to save session {}: {err:#}", input.session_id);
                send(
                    &shared,
                    chat_id,
                    &format!("Не удалось сохранить историю диалога: {err:#}"),
                    None,
                )
                .await;
            }
            if let Err(err) = shared
                .api
                .send_message(chat_id, &answer, Some(input.msg.message_id))
                .await
            {
                error!("failed to send Telegram reply to chat {chat_id}: {err:#}");
            }
        }
        Err(err) => {
            warn!(chat_id, "agent request failed: {err:#}");
            let text = truncate_bytes(&format!("Не удалось получить ответ: {err:#}"), 2500);
            send(&shared, chat_id, &text, Some(input.msg.message_id)).await;
        }
    }
}

async fn send(shared: &Arc<Shared>, chat_id: i64, text: &str, reply_to: Option<i64>) {
    if let Err(err) = shared.api.send_message(chat_id, text, reply_to).await {
        warn!("failed to send Telegram message to chat {chat_id}: {err:#}");
    }
}

async fn chat_lock(shared: &Arc<Shared>, chat_id: i64) -> Arc<AsyncMutex<()>> {
    let mut locks = shared.chat_locks.lock().await;
    locks
        .entry(chat_id)
        .or_insert_with(|| Arc::new(AsyncMutex::new(())))
        .clone()
}

fn cancel_chat(shared: &Arc<Shared>, chat_id: i64) -> bool {
    let token = shared
        .running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&chat_id)
        .map(|(_, token)| token.clone());
    if let Some(token) = token {
        token.cancel();
        true
    } else {
        false
    }
}

fn session_id(msg: &TgMessage, user_id: i64) -> String {
    if msg.is_private() {
        format!("tg:{}", msg.chat_id())
    } else {
        format!("tg:{}:{user_id}", msg.chat_id())
    }
}

fn security_text(shared: &Arc<Shared>) -> String {
    let policy = &shared.runtime.policy;
    let allowed = policy.auto_approve_tools();
    format!(
        "Режим: {}\nПолный доступ: {}\nВсегда разрешены: {}",
        policy.mode(),
        if policy.full_access() {
            "да"
        } else {
            "нет"
        },
        if allowed.is_empty() {
            "—".to_string()
        } else {
            allowed.join(", ")
        }
    )
}

fn help_text(shared: &Arc<Shared>) -> String {
    let tools = tool_names(shared);
    format!(
        "Dictator — личный AI-ассистент.\n\n\
         Диалог:\n\
         /new, /reset — очистить контекст диалога\n\
         /status — настройки, сессия и инструменты\n\
         /stop — прервать текущий запрос\n\n\
         Состояние и автоматизация:\n\
         /memory [list|add|search|delete|clear] — долговременная память\n\
         /tasks [add|done|delete <id>] — задачи\n\
         /agents — профили субагентов\n\
         /automations [enable|disable|delete <id>] — расписания\n\
         /journal [N] — последние записи аудит-журнала\n\
         /skills — доступные навыки\n\
         /secrets — имена сохранённых секретов\n\n\
         Безопасность:\n\
         /security — режим и разрешения\n\
         /mode ask|auto|readonly — сменить режим\n\
         /full on|off — полный доступ\n\
         /allow <tool>, /revoke <tool> — постоянное разрешение\n\n\
         Можно отправлять текст, голосовые/аудио (расшифровка), документы, фото и видео.\n\
         Просто напишите сообщение. Модель: {} / {}.\n\
         Инструменты: {tools}.",
        shared.agent.config().provider.as_str(),
        shared.agent.config().model
    )
}

fn tool_names(shared: &Arc<Shared>) -> String {
    let names = shared.agent.tools().spec_names();
    if names.is_empty() {
        "выключены".to_string()
    } else {
        names.join(", ")
    }
}

async fn status_text(shared: &Arc<Shared>, msg: &TgMessage, user_id: i64) -> String {
    let sid = session_id(msg, user_id);
    let count = {
        let store = shared.sessions.lock().await;
        store.message_count(&sid)
    };
    let running = shared
        .running
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .contains_key(&msg.chat_id());
    let config = shared.agent.config();
    let shell = if config.tools.enabled && config.tools.shell {
        "включён (команды выполняются от вашего пользователя)"
    } else {
        "выключен"
    };
    format!(
        "Провайдер: {}\n\
         Модель: {}\n\
         Сессия: {sid} (сообщений в истории: {count})\n\
         Запрос выполняется: {}\n\
         Безопасность: {} (полный доступ: {})\n\
         Инструменты: {}\n\
         Shell: {shell}\n\
         Workspace: {}",
        config.provider.as_str(),
        config.model,
        if running { "да" } else { "нет" },
        shared.runtime.policy.mode(),
        if shared.runtime.policy.full_access() {
            "да"
        } else {
            "нет"
        },
        tool_names(shared),
        shared.runtime.workspace_dir.display()
    )
}

fn parse_command(text: &str) -> Option<(String, String)> {
    let trimmed = text.trim();
    if !trimmed.starts_with('/') {
        return None;
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let head = parts.next()?;
    let arg = parts.next().unwrap_or("").trim().to_string();
    let command = head
        .trim_start_matches('/')
        .split('@')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if command.is_empty() {
        None
    } else {
        Some((command, arg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands_and_arguments() {
        assert_eq!(
            parse_command(" /pair  abcd1234 "),
            Some(("pair".into(), "abcd1234".into()))
        );
        assert_eq!(
            parse_command("/Status@my_bot"),
            Some(("status".into(), "".into()))
        );
        assert_eq!(parse_command("hello /help"), None);
        assert_eq!(parse_command("/"), None);
    }

    #[test]
    fn media_names_are_sanitized() {
        let attachment = TgAttachment {
            file_id: "x".into(),
            kind: "voice",
            file_name: None,
            mime_type: None,
            file_size: None,
            duration: None,
        };
        let name = media_file_name(&attachment, Some("voice/file_1.oga"));
        assert!(name.ends_with("-file_1.oga"));
        assert!(!name.contains('/'));
    }
}
