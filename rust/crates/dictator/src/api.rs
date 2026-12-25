use anyhow::{bail, Context, Result};
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{
    header::{AUTHORIZATION, HOST},
    Method, Request, StatusCode,
};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use dictator_core::automations::Schedule;
use dictator_core::session::SessionStore;
use dictator_core::{Agent, DenyAll, Runtime, TurnContext};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;
use tracing::warn;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransportKind {
    Tcp,
    UnixSocket,
}

#[derive(Clone)]
struct ApiState {
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    token: Option<String>,
    sessions: Arc<AsyncMutex<SessionStore>>,
    session_locks: Arc<AsyncMutex<HashMap<String, Arc<AsyncMutex<()>>>>>,
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: format!("{err:#}"),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({"ok": false, "error": self.message})),
        )
            .into_response()
    }
}

type ApiResult = std::result::Result<Json<Value>, ApiError>;

pub async fn serve(
    runtime: Arc<Runtime>,
    agent: Arc<Agent>,
    shutdown: Option<CancellationToken>,
) -> Result<()> {
    let api_config = runtime.config.api.clone();
    let token = api_config.resolved_token();
    let addr: SocketAddr = tokio::net::lookup_host(&api_config.bind)
        .await
        .with_context(|| format!("invalid API bind address `{}`", api_config.bind))?
        .next()
        .with_context(|| format!("API bind address `{}` resolved to nothing", api_config.bind))?;
    if token.is_none() {
        if !api_config.allow_unauthenticated_loopback {
            bail!(
                "API token is required (set {} or [api].token)",
                api_config.token_env
            );
        }
        if !addr.ip().is_loopback() {
            bail!(
                "refusing to bind unauthenticated API to non-loopback address {addr}; \
                 configure an API token"
            );
        }
    }

    let sessions = SessionStore::load(runtime.data_dir.join("sessions.json"))?;
    let ipc_socket_path = api_config.resolved_ipc_socket(&runtime.data_dir);
    let ipc_enabled = api_config.ipc_enabled;
    let state = ApiState {
        runtime,
        agent,
        token: token.clone(),
        sessions: Arc::new(AsyncMutex::new(sessions)),
        session_locks: Arc::new(AsyncMutex::new(HashMap::new())),
    };

    let app = build_router(state);

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind API server to {addr}"))?;
    let auth = if token.is_some() {
        "bearer token"
    } else {
        "unauthenticated loopback"
    };
    println!("API сервер: http://{addr} (auth: {auth})");

    let stop = match shutdown {
        Some(t) => t,
        None => {
            let t = CancellationToken::new();
            let t_sig = t.clone();
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                t_sig.cancel();
            });
            t
        }
    };

    #[cfg(unix)]
    let uds_task = if ipc_enabled {
        match bind_unix_socket(&ipc_socket_path) {
            Ok(unix_listener) => {
                println!(
                    "IPC сокет: unix://{} (mode 0600)",
                    ipc_socket_path.display()
                );
                let uds_app = app.clone();
                let uds_stop = stop.clone();
                let cleanup_path = ipc_socket_path.clone();
                Some(tokio::spawn(async move {
                    serve_unix_socket(unix_listener, uds_app, uds_stop).await;
                    let _ = std::fs::remove_file(&cleanup_path);
                }))
            }
            Err(err) => {
                warn!(
                    "Unix IPC socket bind failed at {}: {err:#}",
                    ipc_socket_path.display()
                );
                None
            }
        }
    } else {
        None
    };

    #[cfg(not(unix))]
    let _ = (ipc_socket_path, ipc_enabled);

    #[cfg(unix)]
    let tcp_stop = stop.clone();
    #[cfg(not(unix))]
    let tcp_stop = stop;
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tcp_stop.cancelled().await;
        })
        .await
        .context("API server error")?;

    #[cfg(unix)]
    if let Some(handle) = uds_task {
        stop.cancel();
        let _ = handle.await;
    }

    Ok(())
}

fn build_router(state: ApiState) -> Router {
    let protected = Router::new()
        .route("/v1/status", get(status_info))
        .route("/v1/command", post(run_command))
        .route("/v1/chat", post(chat))
        .route("/v1/sessions", get(list_sessions))
        .route("/v1/sessions/:id", get(get_session).delete(reset_session))
        .route("/v1/tools", get(list_tools))
        .route("/v1/memory", get(memory_list).post(memory_add))
        .route("/v1/memory/:id", axum::routing::delete(memory_delete))
        .route("/v1/tasks", get(tasks_list).post(tasks_add))
        .route("/v1/tasks/:id/complete", post(task_complete))
        .route("/v1/tasks/:id", axum::routing::delete(task_delete))
        .route("/v1/agents", get(agents_list).post(agent_upsert))
        .route("/v1/agents/:name", axum::routing::delete(agent_delete))
        .route(
            "/v1/automations",
            get(automations_list).post(automations_add),
        )
        .route(
            "/v1/automations/:id",
            axum::routing::delete(automations_delete),
        )
        .route("/v1/journal", get(journal_list))
        .route("/v1/security", get(security_get).patch(security_update))
        .route("/v1/secrets", get(secrets_list))
        .route("/v1/skills", get(skills_list))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth));

    Router::new()
        .route("/health", get(health))
        .merge(protected)
        .with_state(state)
}

#[cfg(unix)]
fn bind_unix_socket(path: &std::path::Path) -> Result<tokio::net::UnixListener> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create IPC dir {}", parent.display()))?;
    }
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    let listener = tokio::net::UnixListener::bind(path)
        .with_context(|| format!("failed to bind Unix socket {}", path.display()))?;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    Ok(listener)
}

#[cfg(unix)]
async fn serve_unix_socket(
    listener: tokio::net::UnixListener,
    app: Router,
    shutdown: CancellationToken,
) {
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper_util::rt::TokioIo;
    use tower::ServiceExt;

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => break,
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(pair) => pair,
                    Err(err) => {
                        warn!("Unix IPC accept error: {err:#}");
                        continue;
                    }
                };
                let tower_service = app.clone();
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let hyper_service = service_fn(move |req: hyper::Request<hyper::body::Incoming>| {
                        let svc = tower_service.clone();
                        async move {
                            let mut req = req.map(Body::new);
                            req.extensions_mut().insert(TransportKind::UnixSocket);
                            svc.oneshot(req).await
                        }
                    });
                    if let Err(err) = http1::Builder::new()
                        .serve_connection(io, hyper_service)
                        .await
                    {
                        warn!("Unix IPC connection error: {err:#}");
                    }
                });
            }
        }
    }
}

async fn require_auth(
    State(state): State<ApiState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let transport = request
        .extensions()
        .get::<TransportKind>()
        .copied()
        .unwrap_or(TransportKind::Tcp);

    if let Some(expected) = &state.token {
        let provided = request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .unwrap_or("");
        if !constant_time_eq(provided, expected) {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"ok": false, "error": "unauthorized"})),
            )
                .into_response();
        }
    } else if transport == TransportKind::Tcp {
        // Guard unauthenticated loopback HTTP against browser DNS rebinding attacks.
        if let Some(host_val) = request.headers().get(HOST) {
            let valid = host_val.to_str().map(is_loopback_host).unwrap_or(false);
            if !valid {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "ok": false,
                        "error": "forbidden: non-loopback Host header rejected (DNS rebinding guard)"
                    })),
                )
                    .into_response();
            }
        }
        // Never allow mutating security policies (e.g. full_access=true) over
        // unauthenticated TCP loopback — require either a Bearer token or the
        // 0600 Unix domain socket.
        if request.uri().path() == "/v1/security" && request.method() != Method::GET {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "ok": false,
                    "error": "modifying /v1/security requires a Bearer token (DICTATOR_API_TOKEN) or the 0600 Unix IPC socket"
                })),
            )
                .into_response();
        }
    }
    next.run(request).await
}

fn is_loopback_host(raw: &str) -> bool {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return false;
    }
    let host = if let Some(rest) = trimmed.strip_prefix('[') {
        match rest.split_once(']') {
            Some((addr, suffix)) if suffix.is_empty() || suffix.starts_with(':') => addr,
            _ => return false,
        }
    } else {
        trimmed.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1")
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (left, right) in a.iter().zip(b) {
        diff |= left ^ right;
    }
    diff == 0
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

/// Telegram Desktop (`tdesktop`) & local-client status endpoint mirroring
/// `AIAssistantService`'s `/v1/status` polling contract from original Dictator.
async fn status_info(State(state): State<ApiState>) -> ApiResult {
    let cfg = &state.runtime.config;
    let tools = state.agent.tools().spec_names();
    let sandbox = dictator_core::sandbox::probe_sandbox(&cfg.security.sandbox);
    let ipc_socket = if cfg!(unix) && cfg.api.ipc_enabled {
        Some(
            cfg.api
                .resolved_ipc_socket(&state.runtime.data_dir)
                .display()
                .to_string(),
        )
    } else {
        None
    };
    Ok(Json(json!({
        "ok": true,
        "status": "ready",
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "provider": cfg.provider.as_str(),
        "model": cfg.model,
        "security_mode": state.runtime.policy.mode(),
        "full_access": state.runtime.policy.full_access(),
        "sandbox": sandbox,
        "ipc_socket": ipc_socket,
        "tools_count": tools.len(),
        "memory_count": state.runtime.memory.list(500).len(),
        "tasks_count": state.runtime.tasks.list(None).len(),
        "mcp_enabled": cfg.mcp.enabled,
        "transcription_enabled": cfg.transcription.enabled,
    })))
}

/// Direct slash-command endpoint mirroring `POST /v1/command` from original
/// Dictator (runs locally without spending LLM tokens).
async fn run_command(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let raw = body
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .context("missing non-empty string `command`")?;
    let trimmed = raw.trim_start_matches('/');
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let name = parts.next().unwrap_or("").to_ascii_lowercase();
    let arg = parts.next().unwrap_or("").trim();

    let output = match name.as_str() {
        "commands" | "help" => {
            "/status, /sandbox, /tools, /memory [query], /tasks, /security, /new [session], /commands"
                .to_string()
        }
        "sandbox" => {
            let probe = dictator_core::sandbox::probe_sandbox(&state.runtime.config.security.sandbox);
            format!(
                "sandbox={} (supported={}) — {}",
                probe.backend, probe.supported, probe.detail
            )
        }
        "status" => format!(
            "Dictator v{} ({}) — {} / {} | security={} | tools={}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            state.runtime.config.provider.as_str(),
            state.runtime.config.model,
            state.runtime.policy.mode(),
            state.agent.tools().spec_names().len()
        ),
        "tools" => state.agent.tools().spec_names().join(", "),
        "memory" => {
            let items = if arg.is_empty() {
                state.runtime.memory.list(20)
            } else {
                state.runtime.memory.recall_semantic(arg, 10)
            };
            if items.is_empty() {
                "Memory is empty.".to_string()
            } else {
                items
                    .into_iter()
                    .map(|m| format!("• {}: {}", m.id, m.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "tasks" => {
            let tasks = state.runtime.tasks.list(None);
            if tasks.is_empty() {
                "No tasks.".to_string()
            } else {
                tasks
                    .into_iter()
                    .map(|t| format!("• [{}] {} (P{})", t.status, t.title, t.priority))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "security" => format!(
            "mode={}, full_access={}, always_allow=[{}]",
            state.runtime.policy.mode(),
            state.runtime.policy.full_access(),
            state.runtime.policy.auto_approve_tools().join(", ")
        ),
        "new" | "reset" => {
            let session_name = if arg.is_empty() { "default" } else { arg };
            validate_session_name(session_name)?;
            let sid = format!("api:{session_name}");
            let mut sessions = state.sessions.lock().await;
            sessions.reset_session(&sid)?;
            format!("Reset session `{sid}`.")
        }
        other => format!("Unknown command `/{other}`. Try `/commands`."),
    };

    Ok(Json(json!({
        "ok": true,
        "command": raw,
        "output": output,
    })))
}

async fn chat(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let message = body
        .get("message")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .context("missing non-empty string `message`")?;
    let session_name = body
        .get("session")
        .and_then(Value::as_str)
        .unwrap_or("default")
        .trim();
    validate_session_name(session_name)?;
    let session_id = format!("api:{session_name}");
    let lock = session_lock(&state, &session_id).await;
    let _guard = lock.lock().await;

    let mut history = {
        let sessions = state.sessions.lock().await;
        sessions
            .get(&session_id)
            .map(|session| session.messages.clone())
            .unwrap_or_default()
    };
    let ctx = TurnContext::new(Arc::new(DenyAll)).with_session(session_id.clone());
    let reply = state
        .agent
        .run_with_context(&mut history, message, &ctx)
        .await?;
    {
        let mut sessions = state.sessions.lock().await;
        let session = sessions.session_mut(&session_id);
        session.messages = history;
        session.updated_at = Some(chrono::Utc::now().to_rfc3339());
        sessions.save()?;
    }
    Ok(Json(json!({
        "ok": true,
        "session": session_name,
        "reply": reply,
    })))
}

fn validate_session_name(name: &str) -> Result<()> {
    if name.is_empty() || name.chars().count() > 64 {
        bail!("session name must be 1..=64 characters");
    }
    if name
        .chars()
        .any(|c| c.is_control() || c == '/' || c == '\\' || c == ':')
    {
        bail!("session name contains forbidden characters");
    }
    Ok(())
}

async fn session_lock(state: &ApiState, session_id: &str) -> Arc<AsyncMutex<()>> {
    let mut locks = state.session_locks.lock().await;
    locks
        .entry(session_id.to_string())
        .or_insert_with(|| Arc::new(AsyncMutex::new(())))
        .clone()
}

async fn list_sessions(State(state): State<ApiState>) -> ApiResult {
    let sessions = state.sessions.lock().await;
    let items: Vec<Value> = sessions
        .list()
        .into_iter()
        .map(|session| {
            json!({
                "id": session.id,
                "messages": session.messages.len(),
                "updated_at": session.updated_at,
            })
        })
        .collect();
    Ok(Json(json!({"ok": true, "sessions": items})))
}

async fn get_session(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    let sessions = state.sessions.lock().await;
    let session = sessions
        .get(&id)
        .ok_or_else(|| ApiError::not_found(format!("session `{id}` not found")))?;
    Ok(Json(json!({
        "ok": true,
        "session": {
            "id": session.id,
            "messages": session.messages,
            "updated_at": session.updated_at,
        }
    })))
}

async fn reset_session(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    let mut sessions = state.sessions.lock().await;
    sessions.reset_session(&id)?;
    Ok(Json(json!({"ok": true, "reset": id})))
}

async fn list_tools(State(state): State<ApiState>) -> ApiResult {
    Ok(Json(json!({
        "ok": true,
        "tools": state.agent.tools().specs(),
    })))
}

async fn memory_list(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(20)
        .clamp(1, 500);
    let items = match params.get("query").map(|value| value.trim()) {
        Some(query) if !query.is_empty() => state.runtime.memory.search(query, limit),
        _ => state.runtime.memory.list(limit),
    };
    Ok(Json(json!({"ok": true, "items": items})))
}

async fn memory_add(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let text = body
        .get("text")
        .and_then(Value::as_str)
        .context("missing string `text`")?;
    let tags = body
        .get("tags")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let item = state.runtime.memory.add(text, &tags)?;
    Ok(Json(json!({"ok": true, "item": item})))
}

async fn memory_delete(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    if state.runtime.memory.delete(&id)? {
        Ok(Json(json!({"ok": true, "deleted": id})))
    } else {
        Err(ApiError::not_found(format!("memory `{id}` not found")))
    }
}

async fn tasks_list(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let tasks = state
        .runtime
        .tasks
        .list(params.get("status").map(String::as_str));
    Ok(Json(json!({"ok": true, "tasks": tasks})))
}

async fn tasks_add(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let title = body
        .get("title")
        .and_then(Value::as_str)
        .context("missing string `title`")?;
    let notes = body.get("notes").and_then(Value::as_str).unwrap_or("");
    let priority = body.get("priority").and_then(Value::as_i64);
    let due = body
        .get("due")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let task = state.runtime.tasks.add(title, notes, priority, due)?;
    Ok(Json(json!({"ok": true, "task": task})))
}

async fn task_complete(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    let task = state.runtime.tasks.complete(&id)?;
    Ok(Json(json!({"ok": true, "task": task})))
}

async fn task_delete(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    if state.runtime.tasks.delete(&id)? {
        Ok(Json(json!({"ok": true, "deleted": id})))
    } else {
        Err(ApiError::not_found(format!("task `{id}` not found")))
    }
}

async fn agents_list(State(state): State<ApiState>) -> ApiResult {
    Ok(Json(
        json!({"ok": true, "agents": state.runtime.agents.list()}),
    ))
}

async fn agent_upsert(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .context("missing string `name`")?;
    let description = body
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("");
    let system_prompt = body
        .get("system_prompt")
        .and_then(Value::as_str)
        .context("missing string `system_prompt`")?;
    let model = body
        .get("model")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let provider = body
        .get("provider")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let max_iterations = body
        .get("max_iterations")
        .and_then(Value::as_u64)
        .map(|value| value as usize);
    let tools = body
        .get("tools")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let profile = state.runtime.agents.upsert(
        name,
        description,
        system_prompt,
        model,
        provider,
        max_iterations,
        tools,
    )?;
    Ok(Json(json!({"ok": true, "agent": profile})))
}

async fn agent_delete(State(state): State<ApiState>, Path(name): Path<String>) -> ApiResult {
    if state.runtime.agents.delete(&name)? {
        Ok(Json(json!({"ok": true, "deleted": name})))
    } else {
        Err(ApiError::not_found(format!("agent `{name}` not found")))
    }
}

async fn automations_list(State(state): State<ApiState>) -> ApiResult {
    Ok(Json(json!({
        "ok": true,
        "automations": state.runtime.automations.list(),
    })))
}

async fn automations_add(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .context("missing string `name`")?;
    let prompt = body
        .get("prompt")
        .and_then(Value::as_str)
        .context("missing string `prompt`")?;
    let schedule_value = body
        .get("schedule")
        .cloned()
        .context("missing object `schedule`")?;
    let schedule: Schedule = serde_json::from_value(schedule_value).map_err(anyhow::Error::from)?;
    let deliver = body
        .get("deliver")
        .and_then(Value::as_str)
        .unwrap_or("local");
    let chat_id = body.get("chat_id").and_then(Value::as_i64);
    let session_id = body
        .get("session_id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let item = state
        .runtime
        .automations
        .add(name, prompt, schedule, deliver, chat_id, session_id)?;
    Ok(Json(json!({"ok": true, "automation": item})))
}

async fn automations_delete(State(state): State<ApiState>, Path(id): Path<String>) -> ApiResult {
    if state.runtime.automations.delete(&id)? {
        Ok(Json(json!({"ok": true, "deleted": id})))
    } else {
        Err(ApiError::not_found(format!("automation `{id}` not found")))
    }
}

async fn journal_list(
    State(state): State<ApiState>,
    Query(params): Query<HashMap<String, String>>,
) -> ApiResult {
    let limit = params
        .get("limit")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(50)
        .clamp(1, 500);
    let entries = state.runtime.journal.tail(limit)?;
    Ok(Json(json!({"ok": true, "entries": entries})))
}

fn security_value(state: &ApiState) -> Value {
    json!({
        "ok": true,
        "mode": state.runtime.policy.mode(),
        "full_access": state.runtime.policy.full_access(),
        "always_allow_tools": state.runtime.policy.auto_approve_tools(),
        "blocked_tools": state.runtime.config.security.blocked_tools,
        "sandbox": dictator_core::sandbox::probe_sandbox(&state.runtime.config.security.sandbox),
    })
}

async fn security_get(State(state): State<ApiState>) -> ApiResult {
    Ok(Json(security_value(&state)))
}

async fn security_update(State(state): State<ApiState>, Json(body): Json<Value>) -> ApiResult {
    if let Some(mode) = body.get("mode").and_then(Value::as_str) {
        state.runtime.policy.set_mode(mode)?;
    }
    if let Some(enabled) = body.get("full_access").and_then(Value::as_bool) {
        state.runtime.policy.set_full_access(enabled)?;
    }
    if let Some(tool) = body.get("allow_tool").and_then(Value::as_str) {
        state.runtime.policy.allow_tool_always(tool)?;
    }
    if let Some(tool) = body.get("revoke_tool").and_then(Value::as_str) {
        state.runtime.policy.revoke_always_allow(tool)?;
    }
    Ok(Json(security_value(&state)))
}

async fn secrets_list(State(state): State<ApiState>) -> ApiResult {
    Ok(Json(json!({
        "ok": true,
        "secrets": state.runtime.secrets.list(),
    })))
}

async fn skills_list(State(state): State<ApiState>) -> ApiResult {
    let skills: Vec<Value> = state
        .runtime
        .skills
        .list()
        .into_iter()
        .map(|skill| json!({"name": skill.name, "description": skill.description}))
        .collect();
    Ok(Json(json!({"ok": true, "skills": skills})))
}

/// Helper used by daemon startup to log and ignore API bind failures.
pub fn log_api_error(err: anyhow::Error) {
    warn!("API server stopped: {err:#}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_names_are_validated() {
        assert!(validate_session_name("default").is_ok());
        assert!(validate_session_name("work-2026").is_ok());
        assert!(validate_session_name("").is_err());
        assert!(validate_session_name("a/b").is_err());
        assert!(validate_session_name("a:b").is_err());
    }

    #[test]
    fn tokens_compare_in_constant_time() {
        assert!(constant_time_eq("secret", "secret"));
        assert!(!constant_time_eq("secret", "secrex"));
        assert!(!constant_time_eq("secret", "short"));
    }

    #[test]
    fn loopback_host_validation_blocks_dns_rebinding() {
        assert!(is_loopback_host("127.0.0.1"));
        assert!(is_loopback_host("127.0.0.1:8787"));
        assert!(is_loopback_host("localhost"));
        assert!(is_loopback_host("localhost:8787"));
        assert!(is_loopback_host("[::1]"));
        assert!(is_loopback_host("[::1]:8787"));
        assert!(!is_loopback_host("evil.example.com:8787"));
        assert!(!is_loopback_host("127.0.0.1.evil.com"));
        assert!(!is_loopback_host(""));
    }

    #[tokio::test]
    async fn unauthenticated_tcp_blocks_security_patch_and_foreign_host() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = tempfile::tempdir().unwrap();
        let mut cfg = dictator_core::Config::default();
        cfg.tools.workspace_dir = Some(dir.path().join("ws"));
        cfg.tools.web = false;
        cfg.api_key = Some("test-key".into());
        let runtime = Runtime::load_in(cfg, dir.path().join("data")).unwrap();
        let agent = Arc::new(Agent::from_runtime(runtime.clone()).await.unwrap());
        let sessions = SessionStore::load(runtime.data_dir.join("sessions.json")).unwrap();
        let state = ApiState {
            runtime,
            agent,
            token: None,
            sessions: Arc::new(AsyncMutex::new(sessions)),
            session_locks: Arc::new(AsyncMutex::new(HashMap::new())),
        };
        let app = build_router(state);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // 1. Foreign Host header -> 403 Forbidden (DNS rebinding guard)
        let mut s1 = tokio::net::TcpStream::connect(addr).await.unwrap();
        s1.write_all(
            b"GET /v1/status HTTP/1.1\r\nHost: evil.attacker.test:8787\r\nConnection: close\r\n\r\n",
        )
        .await
        .unwrap();
        let mut r1 = String::new();
        s1.read_to_string(&mut r1).await.unwrap();
        assert!(r1.starts_with("HTTP/1.1 403"), "expected 403, got: {r1}");

        // 2. Unauthenticated PATCH /v1/security over TCP -> 403 Forbidden
        let body = r#"{"full_access":true}"#;
        let req2 = format!(
            "PATCH /v1/security HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            addr.port(),
            body.len(),
            body
        );
        let mut s2 = tokio::net::TcpStream::connect(addr).await.unwrap();
        s2.write_all(req2.as_bytes()).await.unwrap();
        let mut r2 = String::new();
        s2.read_to_string(&mut r2).await.unwrap();
        assert!(r2.starts_with("HTTP/1.1 403"), "expected 403, got: {r2}");

        server.abort();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_socket_ipc_serves_health_and_status() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let dir = tempfile::tempdir().unwrap();
        let mut cfg = dictator_core::Config::default();
        cfg.tools.workspace_dir = Some(dir.path().join("ws"));
        cfg.tools.web = false;
        cfg.api_key = Some("test-key".into());
        let runtime = Runtime::load_in(cfg, dir.path().join("data")).unwrap();
        let agent = Arc::new(Agent::from_runtime(runtime.clone()).await.unwrap());
        let sessions = SessionStore::load(runtime.data_dir.join("sessions.json")).unwrap();
        let state = ApiState {
            runtime,
            agent,
            token: None,
            sessions: Arc::new(AsyncMutex::new(sessions)),
            session_locks: Arc::new(AsyncMutex::new(HashMap::new())),
        };

        let sock_path = dir.path().join("dictator-test.sock");
        let listener = bind_unix_socket(&sock_path).unwrap();
        let app = build_router(state);
        let cancel = CancellationToken::new();
        let server_cancel = cancel.clone();
        let handle = tokio::spawn(async move {
            serve_unix_socket(listener, app, server_cancel).await;
        });

        let mut stream = tokio::net::UnixStream::connect(&sock_path).await.unwrap();
        stream
            .write_all(b"GET /v1/status HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "got: {response}");
        assert!(response.contains("\"status\":\"ready\""), "got: {response}");
        assert!(response.contains("\"sandbox\""), "got: {response}");

        cancel.cancel();
        let _ = handle.await;
    }
}
