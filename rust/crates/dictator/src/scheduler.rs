use anyhow::{bail, Context, Result};
use chrono::Utc;
use dictator_core::automations::Automation;
use dictator_core::journal::JournalEntry;
use dictator_core::session::SessionStore;
use dictator_core::telegram::{PairingManager, TelegramApi};
use dictator_core::{text::truncate_bytes, Agent, DenyAll, Runtime, TurnContext};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};

/// Foreground scheduler loop. Due automations are advanced in the store before
/// execution so the same run cannot be dispatched twice.
pub async fn run_loop(runtime: Arc<Runtime>, shutdown: CancellationToken) -> Result<()> {
    if !runtime.automations_enabled() {
        bail!("automations are disabled in [automations]");
    }
    let agent = Arc::new(Agent::from_runtime(runtime.clone()).await?);
    run_loop_with_agent(runtime, agent, shutdown).await
}

/// Same loop as [`run_loop`] but reuses an already initialized agent (used by
/// daemon mode so MCP servers and environment checks are not duplicated).
pub async fn run_loop_with_agent(
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    shutdown: CancellationToken,
) -> Result<()> {
    if !runtime.automations_enabled() {
        bail!("automations are disabled in [automations]");
    }
    let sessions = Arc::new(AsyncMutex::new(SessionStore::load(
        runtime.data_dir.join("sessions.json"),
    )?));
    let tick = Duration::from_secs(runtime.config.automations.tick_secs.max(1));
    info!("scheduler started (tick {}s)", tick.as_secs());

    loop {
        if shutdown.is_cancelled() {
            break;
        }
        if let Err(err) = tick_once(runtime.clone(), agent.clone(), sessions.clone()).await {
            warn!("scheduler tick failed: {err:#}");
        }
        tokio::select! {
            _ = shutdown.cancelled() => break,
            _ = tokio::time::sleep(tick) => {}
        }
    }
    info!("scheduler stopped");
    Ok(())
}

async fn tick_once(
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    sessions: Arc<AsyncMutex<SessionStore>>,
) -> Result<()> {
    let now = Utc::now().timestamp();
    for item in runtime.automations.due(now) {
        let next = match item.schedule.next_after(now) {
            Ok(next) => next,
            Err(err) => {
                let message = format!("invalid schedule: {err:#}");
                let _ = runtime
                    .automations
                    .mark_run(&item.id, now, None, "error", &message);
                continue;
            }
        };
        // Advance the schedule first to prevent duplicate dispatch on overlap.
        runtime
            .automations
            .mark_run(&item.id, now, next, "running", "")?;
        let runtime = runtime.clone();
        let agent = agent.clone();
        let sessions = sessions.clone();
        let id = item.id.clone();
        tokio::spawn(async move {
            execute_automation(runtime, agent, sessions, item, now, next).await;
        });
        info!(automation = %id, "dispatched automation");
    }
    Ok(())
}

async fn execute_automation(
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    sessions: Arc<AsyncMutex<SessionStore>>,
    item: Automation,
    started_at: i64,
    next_run_at: Option<i64>,
) {
    let session_id = item
        .session_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| format!("automation:{}", item.id));
    let mut history = {
        let store = sessions.lock().await;
        store
            .get(&session_id)
            .map(|session| session.messages.clone())
            .unwrap_or_default()
    };
    let ctx = TurnContext::new(Arc::new(DenyAll)).with_session(session_id.clone());
    let run_result = agent
        .run_with_context(&mut history, &item.prompt, &ctx)
        .await;

    let mut status = "ok";
    let mut output = match run_result {
        Ok(answer) => {
            let save_result = {
                let mut store = sessions.lock().await;
                let session = store.session_mut(&session_id);
                session.messages = history;
                session.updated_at = Some(Utc::now().to_rfc3339());
                store.save()
            };
            if let Err(err) = save_result {
                warn!(automation = %item.id, "failed to save automation session: {err:#}");
            }
            answer
        }
        Err(err) => {
            status = "error";
            format!("Automation failed: {err:#}")
        }
    };

    if item.deliver == "telegram" {
        if let Err(err) = deliver_telegram(&runtime, &item, &output).await {
            status = "error";
            output.push_str(&format!("\n\nTelegram delivery failed: {err:#}"));
        }
    }

    if let Err(err) =
        runtime
            .automations
            .mark_run(&item.id, started_at, next_run_at, status, &output)
    {
        warn!(automation = %item.id, "failed to update automation state: {err:#}");
    }

    let redacted = redact_result(&runtime, &truncate_bytes(&output, 2000));
    let entry = JournalEntry::new("automation")
        .actor("scheduler")
        .session(session_id)
        .tool(item.id.clone())
        .decision(status)
        .details(serde_json::json!({
            "name": item.name,
            "result": redacted,
            "next_run_at": next_run_at,
        }));
    if let Err(err) = runtime.journal.append(&entry) {
        warn!("failed to append automation journal entry: {err:#}");
    }
    if status == "ok" {
        info!(automation = %item.id, "automation completed");
    } else {
        error!(automation = %item.id, "automation failed: {}", truncate_bytes(&output, 500));
    }
}

async fn deliver_telegram(runtime: &Runtime, item: &Automation, output: &str) -> Result<()> {
    let config = &runtime.config;
    let token = config.telegram.resolved_token().ok_or_else(|| {
        anyhow::anyhow!(
            "Telegram token is not set ({}) for automation delivery",
            config.telegram.token_env
        )
    })?;
    let owner = if let Some(chat_id) = item.chat_id {
        Some(chat_id)
    } else if let Some(owner) = config.telegram.owner_id {
        Some(owner)
    } else {
        PairingManager::load(
            runtime.data_dir.join("state.json"),
            None,
            config.telegram.pairing_ttl_secs,
        )?
        .owner_id()
    };
    let chat_id =
        owner.context("no Telegram chat_id configured for automation and owner is not paired")?;
    let api = TelegramApi::new(token, config.telegram.api_base())?;
    let text = format!("⏰ {}\n\n{output}", item.name);
    api.send_message(chat_id, &text, None).await?;
    Ok(())
}

fn redact_result(runtime: &Runtime, text: &str) -> String {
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
