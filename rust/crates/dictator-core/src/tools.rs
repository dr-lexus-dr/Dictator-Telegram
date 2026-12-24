use crate::automations::Schedule;
use crate::config::Config;
use crate::llm::ToolSpec;
use crate::mcp::McpManager;
use crate::runtime::Runtime;
use crate::tasks::TaskPatch;
use crate::text::truncate_bytes;
use crate::transcribe::transcribe_file;
use crate::web::WebClient;
use anyhow::{anyhow, bail, Context, Result};
use async_trait::async_trait;
use chrono::Utc;
use futures_util::future::BoxFuture;
use globset::GlobBuilder;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::fs;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use walkdir::WalkDir;

#[async_trait]
pub trait Tool: Send + Sync {
    fn spec(&self) -> ToolSpec;
    async fn call(&self, args: Value) -> Result<String>;
}

#[derive(Clone)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn empty() -> Self {
        Self {
            tools: BTreeMap::new(),
        }
    }

    /// Tools that do not need shared runtime stores. Kept synchronous for
    /// embedding and tests; use [`ToolRegistry::from_runtime`] for the full set.
    pub fn from_config(config: &Config) -> Result<Self> {
        let mut registry = Self::empty();
        if !config.tools.enabled {
            return Ok(registry);
        }
        registry.add_workspace_tools(config, Workspace::from_config(config)?)?;
        Ok(registry)
    }

    fn add_workspace_tools(&mut self, config: &Config, workspace: Workspace) -> Result<()> {
        if !config.tools.files
            && !config.tools.editing
            && !config.tools.shell
            && !config.tools.codex
        {
            return Ok(());
        }
        if config.tools.files {
            self.insert(Arc::new(ListDirTool {
                workspace: workspace.clone(),
            }));
            self.insert(Arc::new(ReadFileTool {
                workspace: workspace.clone(),
            }));
            self.insert(Arc::new(WriteFileTool {
                workspace: workspace.clone(),
            }));
        }
        if config.tools.editing {
            self.add_editing_tools(workspace.clone());
        }
        if config.tools.codex {
            self.insert(Arc::new(CodexExecTool {
                workspace: workspace.clone(),
                timeout_secs: config.tools.shell_timeout_secs.max(180),
            }));
        }
        if config.tools.shell {
            self.insert(Arc::new(ShellTool {
                workspace,
                timeout_secs: config.tools.shell_timeout_secs.max(1),
            }));
        }
        Ok(())
    }

    fn add_editing_tools(&mut self, workspace: Workspace) {
        add_fn(
            self,
            "edit_file",
            "Replace text in an existing UTF-8 file inside the workspace. By default old_string must occur exactly once.",
            json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Workspace-relative file path."},
                    "old_string": {"type": "string", "description": "Exact text to replace."},
                    "new_string": {"type": "string", "description": "Replacement text."},
                    "replace_all": {"type": "boolean", "description": "Replace every occurrence instead of requiring uniqueness.", "default": false}
                },
                "required": ["path", "old_string", "new_string"],
                "additionalProperties": false
            }),
            {
                let workspace = workspace.clone();
                move |args| {
                    let workspace = workspace.clone();
                    async move {
                        let raw = required_str(&args, "path")?;
                        let old = required_str(&args, "old_string")?;
                        let new = required_str(&args, "new_string")?;
                        let replace_all = args
                            .get("replace_all")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        if old.is_empty() {
                            bail!("`old_string` must not be empty");
                        }
                        let path = workspace.resolve_existing(raw)?;
                        let meta = fs::metadata(&path).await?;
                        if meta.is_dir() {
                            bail!("`{raw}` is a directory");
                        }
                        if meta.len() > workspace.max_read_bytes.max(4_000_000) as u64 {
                            bail!("`{raw}` is too large to edit safely");
                        }
                        let text = fs::read_to_string(&path)
                            .await
                            .with_context(|| format!("failed to read `{raw}` as UTF-8"))?;
                        let count = text.matches(old).count();
                        if count == 0 {
                            bail!("`old_string` was not found in `{raw}`");
                        }
                        if count > 1 && !replace_all {
                            bail!(
                                "`old_string` occurs {count} times in `{raw}`; provide more context or set replace_all=true"
                            );
                        }
                        let updated = if replace_all {
                            text.replace(old, new)
                        } else {
                            text.replacen(old, new, 1)
                        };
                        fs::write(&path, updated.as_bytes())
                            .await
                            .with_context(|| format!("failed to write `{raw}`"))?;
                        Ok(format!(
                            "Replaced {count} occurrence(s) in {}",
                            workspace.relative(&path)
                        ))
                    }
                }
            },
        );

        add_fn(
            self,
            "make_dir",
            "Create a directory (and parents) inside the workspace.",
            json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Workspace-relative directory path."}
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            {
                let workspace = workspace.clone();
                move |args| {
                    let workspace = workspace.clone();
                    async move {
                        let raw = required_str(&args, "path")?;
                        let lexical = workspace.lexical(raw)?;
                        if lexical == workspace.root {
                            return Ok("Directory already exists: .".into());
                        }
                        let target = workspace.resolve_for_write(raw)?;
                        fs::create_dir_all(&target)
                            .await
                            .with_context(|| format!("failed to create directory `{raw}`"))?;
                        Ok(format!("Created directory {}", workspace.relative(&target)))
                    }
                }
            },
        );

        add_fn(
            self,
            "move_file",
            "Move or rename a file or directory inside the workspace.",
            json!({
                "type": "object",
                "properties": {
                    "source": {"type": "string", "description": "Existing workspace-relative path."},
                    "destination": {"type": "string", "description": "New workspace-relative path."},
                    "overwrite": {"type": "boolean", "description": "Overwrite an existing destination file.", "default": false}
                },
                "required": ["source", "destination"],
                "additionalProperties": false
            }),
            {
                let workspace = workspace.clone();
                move |args| {
                    let workspace = workspace.clone();
                    async move {
                        let source_raw = required_str(&args, "source")?;
                        let dest_raw = required_str(&args, "destination")?;
                        let overwrite = args
                            .get("overwrite")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let source = workspace.resolve_existing(source_raw)?;
                        if source == workspace.root {
                            bail!("cannot move the workspace root");
                        }
                        let dest_lexical = workspace.lexical(dest_raw)?;
                        if dest_lexical == workspace.root {
                            bail!("cannot overwrite the workspace root");
                        }
                        if dest_lexical.starts_with(&source) {
                            bail!("cannot move `{source_raw}` into itself");
                        }
                        let parent = dest_lexical
                            .parent()
                            .ok_or_else(|| anyhow!("`{dest_raw}` has no parent directory"))?;
                        fs::create_dir_all(parent).await.with_context(|| {
                            format!("failed to create parent directory for `{dest_raw}`")
                        })?;
                        let dest = workspace.resolve_for_write(dest_raw)?;
                        if fs::symlink_metadata(&dest).await.is_ok() && !overwrite {
                            bail!("destination `{dest_raw}` already exists (set overwrite=true)");
                        }
                        match fs::rename(&source, &dest).await {
                            Ok(()) => {}
                            Err(_) => {
                                // Cross-device (or Windows existing target) fallback.
                                if fs::metadata(&source).await?.is_dir() {
                                    bail!("cannot move directory across filesystems");
                                }
                                if overwrite {
                                    let _ = fs::remove_file(&dest).await;
                                }
                                fs::copy(&source, &dest).await.with_context(|| {
                                    format!("failed to copy `{source_raw}` to `{dest_raw}`")
                                })?;
                                fs::remove_file(&source).await.with_context(|| {
                                    format!("failed to remove `{source_raw}` after copy")
                                })?;
                            }
                        }
                        Ok(format!(
                            "Moved {} -> {}",
                            workspace.relative(&source),
                            workspace.relative(&dest)
                        ))
                    }
                }
            },
        );

        add_fn(
            self,
            "delete_file",
            "Delete a file, or a directory when recursive=true, inside the workspace.",
            json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Workspace-relative path."},
                    "recursive": {"type": "boolean", "description": "Allow deleting non-empty directories.", "default": false}
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            {
                let workspace = workspace.clone();
                move |args| {
                    let workspace = workspace.clone();
                    async move {
                        let raw = required_str(&args, "path")?;
                        let recursive = args
                            .get("recursive")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        let path = workspace.resolve_existing(raw)?;
                        if path == workspace.root {
                            bail!("cannot delete the workspace root");
                        }
                        let meta = fs::metadata(&path).await?;
                        if meta.is_dir() {
                            if !recursive {
                                bail!("`{raw}` is a directory; set recursive=true to delete it");
                            }
                            fs::remove_dir_all(&path)
                                .await
                                .with_context(|| format!("failed to delete `{raw}`"))?;
                        } else {
                            fs::remove_file(&path)
                                .await
                                .with_context(|| format!("failed to delete `{raw}`"))?;
                        }
                        Ok(format!("Deleted {}", workspace.relative(&path)))
                    }
                }
            },
        );

        add_fn(
            self,
            "search_files",
            "Find files by glob and/or search text inside workspace files.",
            json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Base workspace-relative directory. Defaults to \".\".", "default": "."},
                    "pattern": {"type": "string", "description": "Glob over relative paths, e.g. `**/*.rs`. Defaults to `*`."},
                    "query": {"type": "string", "description": "Optional case-insensitive substring to search in file contents."},
                    "max_results": {"type": "integer", "description": "Maximum matches (1..=200).", "default": 50}
                },
                "additionalProperties": false
            }),
            {
                let workspace = workspace.clone();
                move |args| {
                    let workspace = workspace.clone();
                    async move {
                        let raw_path = args.get("path").and_then(Value::as_str).unwrap_or(".");
                        let pattern = args.get("pattern").and_then(Value::as_str).unwrap_or("*");
                        let query = args
                            .get("query")
                            .and_then(Value::as_str)
                            .map(|value| value.to_lowercase())
                            .filter(|value| !value.is_empty());
                        let max_results = args
                            .get("max_results")
                            .and_then(Value::as_u64)
                            .unwrap_or(50)
                            .clamp(1, 200) as usize;
                        let base = workspace.resolve_existing(raw_path)?;
                        let matcher = GlobBuilder::new(pattern)
                            .literal_separator(false)
                            .build()
                            .with_context(|| format!("invalid glob pattern `{pattern}`"))?
                            .compile_matcher();
                        let mut results: Vec<String> = Vec::new();
                        let mut truncated = false;
                        for entry in WalkDir::new(&base)
                            .follow_links(false)
                            .into_iter()
                            .flatten()
                        {
                            if results.len() >= max_results {
                                truncated = true;
                                break;
                            }
                            let file_type = entry.file_type();
                            if !file_type.is_file() {
                                continue;
                            }
                            let rel = entry
                                .path()
                                .strip_prefix(&workspace.root)
                                .unwrap_or(entry.path());
                            let rel_text = rel.to_string_lossy().replace('\\', "/");
                            if !matcher.is_match(&rel_text) && !matcher.is_match(rel) {
                                continue;
                            }
                            if let Some(query) = &query {
                                let meta = entry.metadata().ok();
                                if meta
                                    .map(|m| m.len() > workspace.max_read_bytes as u64)
                                    .unwrap_or(true)
                                {
                                    continue;
                                }
                                let Ok(text) = fs::read_to_string(entry.path()).await else {
                                    continue;
                                };
                                for (line_no, line) in text.lines().enumerate() {
                                    if line.to_lowercase().contains(query) {
                                        let snippet = truncate_bytes(line.trim(), 300);
                                        results
                                            .push(format!("{rel_text}:{}: {snippet}", line_no + 1));
                                        if results.len() >= max_results {
                                            truncated = true;
                                            break;
                                        }
                                    }
                                }
                            } else {
                                results.push(rel_text);
                            }
                        }
                        if results.is_empty() {
                            return Ok("(no matches)".into());
                        }
                        if truncated {
                            results.push("…[more matches not shown]".into());
                        }
                        Ok(truncate_bytes(
                            &results.join("\n"),
                            workspace.max_output_bytes,
                        ))
                    }
                }
            },
        );
    }

    /// Build the complete toolset backed by shared runtime services, including
    /// web, persistent stores, policy/secrets, transcription and MCP servers.
    pub async fn from_runtime(runtime: Arc<Runtime>) -> Result<Self> {
        let config = &runtime.config;
        let mut registry = Self::empty();
        if !config.tools.enabled {
            return Ok(registry);
        }
        let workspace = Workspace::from_config(config)?;
        registry.add_workspace_tools(config, workspace.clone())?;
        registry
            .add_service_tools(runtime.clone(), workspace)
            .await?;
        Ok(registry)
    }

    async fn add_service_tools(
        &mut self,
        runtime: Arc<Runtime>,
        workspace: Workspace,
    ) -> Result<()> {
        let config = &runtime.config;

        // Time is always useful and harmless.
        add_fn(
            self,
            "time_now",
            "Return the current UTC time in RFC 3339 and Unix timestamp form.",
            json!({"type": "object", "properties": {}, "additionalProperties": false}),
            |_args| async move {
                let now = Utc::now();
                Ok(format!("{}\nunix: {}", now.to_rfc3339(), now.timestamp()))
            },
        );

        if config.tools.web {
            let client = WebClient::from_config(&config.tools);
            add_fn(
                self,
                "web_fetch",
                "Fetch an HTTP(S) URL and return compact text. Private/loopback/link-local addresses are blocked by default.",
                json!({
                    "type": "object",
                    "properties": {
                        "url": {"type": "string", "description": "HTTP or HTTPS URL."}
                    },
                    "required": ["url"],
                    "additionalProperties": false
                }),
                {
                    let client = client.clone();
                    move |args| {
                        let client = client.clone();
                        async move { client.fetch_text(required_str(&args, "url")?).await }
                    }
                },
            );
            add_fn(
                self,
                "web_search",
                "Search the web and return a short list of titles, links and snippets.",
                json!({
                    "type": "object",
                    "properties": {
                        "query": {"type": "string", "description": "Search query."}
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
                {
                    move |args| {
                        let client = client.clone();
                        async move { client.search(required_str(&args, "query")?).await }
                    }
                },
            );
        }

        if runtime.memory_enabled() {
            add_fn(
                self,
                "memory_add",
                "Store a durable fact or preference in long-term memory.",
                json!({
                    "type": "object",
                    "properties": {
                        "text": {"type": "string", "description": "Fact to remember."},
                        "tags": {"type": "array", "items": {"type": "string"}, "description": "Optional tags."}
                    },
                    "required": ["text"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let text = required_str(&args, "text")?;
                            let tags = string_array(args.get("tags"));
                            let item = runtime.memory.add(text, &tags)?;
                            Ok(format!("Stored memory {}: {}", item.id, item.text))
                        }
                    }
                },
            );
            add_fn(
                self,
                "memory_search",
                "Deep Memory semantic + keyword search across long-term memory using local 256-dim vector embeddings.",
                json!({
                    "type": "object",
                    "properties": {
                        "query": {"type": "string"},
                        "limit": {"type": "integer", "default": 10}
                    },
                    "required": ["query"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let query = required_str(&args, "query")?;
                            let limit =
                                args.get("limit").and_then(Value::as_u64).unwrap_or(10) as usize;
                            let hits = runtime.memory.deep_recall(query, limit.clamp(1, 100));
                            pretty(&hits)
                        }
                    }
                },
            );
            add_fn(
                self,
                "memory_list",
                "List recent entries from long-term memory.",
                json!({
                    "type": "object",
                    "properties": {"limit": {"type": "integer", "default": 20}},
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let limit =
                                args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
                            pretty(&runtime.memory.list(limit.clamp(1, 500)))
                        }
                    }
                },
            );
            add_fn(
                self,
                "memory_delete",
                "Delete a long-term memory entry by id.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let removed = runtime.memory.delete(id)?;
                            Ok(if removed {
                                format!("Deleted memory {id}")
                            } else {
                                format!("Memory {id} not found")
                            })
                        }
                    }
                },
            );
        }

        if runtime.tasks_enabled() {
            add_fn(
                self,
                "task_add",
                "Create a task/todo item.",
                json!({
                    "type": "object",
                    "properties": {
                        "title": {"type": "string"},
                        "notes": {"type": "string", "default": ""},
                        "priority": {"type": "integer", "minimum": 1, "maximum": 5, "description": "1 is highest priority, 5 lowest.", "default": 3},
                        "due": {"type": "string", "description": "Optional due date/time as free-form text or ISO date."}
                    },
                    "required": ["title"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let title = required_str(&args, "title")?;
                            let notes = args.get("notes").and_then(Value::as_str).unwrap_or("");
                            let priority = args.get("priority").and_then(Value::as_i64);
                            let due = args
                                .get("due")
                                .and_then(Value::as_str)
                                .map(ToOwned::to_owned);
                            let task = runtime.tasks.add(title, notes, priority, due)?;
                            pretty(&task)
                        }
                    }
                },
            );
            add_fn(
                self,
                "task_list",
                "List tasks, optionally filtered by status (todo, in_progress, done, cancelled).",
                json!({
                    "type": "object",
                    "properties": {"status": {"type": "string"}},
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let status = args.get("status").and_then(Value::as_str);
                            pretty(&runtime.tasks.list(status))
                        }
                    }
                },
            );
            add_fn(
                self,
                "task_get",
                "Get one task by id.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let task = runtime
                                .tasks
                                .get(id)
                                .with_context(|| format!("task `{id}` not found"))?;
                            pretty(&task)
                        }
                    }
                },
            );
            add_fn(
                self,
                "task_update",
                "Update fields of a task.",
                json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string"},
                        "title": {"type": "string"},
                        "notes": {"type": "string"},
                        "status": {"type": "string", "enum": ["todo", "in_progress", "done", "cancelled"]},
                        "priority": {"type": "integer", "minimum": 1, "maximum": 5},
                        "due": {"type": ["string", "null"]}
                    },
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let mut patch = TaskPatch::default();
                            if let Some(value) = args.get("title").and_then(Value::as_str) {
                                patch.title = Some(value.to_string());
                            }
                            if let Some(value) = args.get("notes").and_then(Value::as_str) {
                                patch.notes = Some(value.to_string());
                            }
                            if let Some(value) = args.get("status").and_then(Value::as_str) {
                                patch.status = Some(value.to_string());
                            }
                            if let Some(value) = args.get("priority") {
                                patch.priority =
                                    Some(value.as_i64().context("`priority` must be an integer")?);
                            }
                            if let Some(value) = args.get("due") {
                                patch.due = Some(if value.is_null() {
                                    None
                                } else {
                                    Some(
                                        value
                                            .as_str()
                                            .context("`due` must be a string or null")?
                                            .to_string(),
                                    )
                                });
                            }
                            let task = runtime.tasks.update(id, patch)?;
                            pretty(&task)
                        }
                    }
                },
            );
            add_fn(
                self,
                "task_complete",
                "Mark a task as done.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let task = runtime.tasks.complete(required_str(&args, "id")?)?;
                            pretty(&task)
                        }
                    }
                },
            );
            add_fn(
                self,
                "task_delete",
                "Delete a task by id.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let removed = runtime.tasks.delete(id)?;
                            Ok(if removed {
                                format!("Deleted task {id}")
                            } else {
                                format!("Task {id} not found")
                            })
                        }
                    }
                },
            );
        }

        if runtime.agents_enabled() {
            add_fn(
                self,
                "agent_list",
                "List persisted sub-agent profiles.",
                json!({"type": "object", "properties": {}, "additionalProperties": false}),
                {
                    let runtime = runtime.clone();
                    move |_args| {
                        let runtime = runtime.clone();
                        async move { pretty(&runtime.agents.list()) }
                    }
                },
            );
            add_fn(
                self,
                "agent_get",
                "Get one persisted sub-agent profile by name.",
                json!({
                    "type": "object",
                    "properties": {"name": {"type": "string"}},
                    "required": ["name"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let name = required_str(&args, "name")?;
                            let profile = runtime
                                .agents
                                .get(name)
                                .with_context(|| format!("agent `{name}` not found"))?;
                            pretty(&profile)
                        }
                    }
                },
            );
            add_fn(
                self,
                "agent_upsert",
                "Create or update a reusable sub-agent profile. Call it with agent_call.",
                json!({
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "description": "Letters, digits, '-' or '_'."},
                        "description": {"type": "string"},
                        "system_prompt": {"type": "string"},
                        "model": {"type": "string"},
                        "provider": {"type": "string", "enum": ["openai", "openrouter", "anthropic", "ollama"]},
                        "max_iterations": {"type": "integer"},
                        "tools": {"type": "array", "items": {"type": "string"}, "description": "Allowed tool names; empty means all."}
                    },
                    "required": ["name", "system_prompt"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let name = required_str(&args, "name")?;
                            let description = args
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("");
                            let system_prompt = required_str(&args, "system_prompt")?;
                            let model = args
                                .get("model")
                                .and_then(Value::as_str)
                                .map(ToOwned::to_owned);
                            let provider = args
                                .get("provider")
                                .and_then(Value::as_str)
                                .map(ToOwned::to_owned);
                            let max_iterations = args
                                .get("max_iterations")
                                .and_then(Value::as_u64)
                                .map(|v| v as usize);
                            let tools = string_array(args.get("tools"));
                            let profile = runtime.agents.upsert(
                                name,
                                description,
                                system_prompt,
                                model,
                                provider,
                                max_iterations,
                                tools,
                            )?;
                            pretty(&profile)
                        }
                    }
                },
            );
            add_fn(
                self,
                "agent_delete",
                "Delete a sub-agent profile by name.",
                json!({
                    "type": "object",
                    "properties": {"name": {"type": "string"}},
                    "required": ["name"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let name = required_str(&args, "name")?;
                            let removed = runtime.agents.delete(name)?;
                            Ok(if removed {
                                format!("Deleted agent {name}")
                            } else {
                                format!("Agent {name} not found")
                            })
                        }
                    }
                },
            );
            add_fn(
                self,
                "agent_call",
                "Delegate a focused task to a persisted sub-agent profile and return its answer.",
                json!({
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "description": "Profile name."},
                        "prompt": {"type": "string", "description": "Task for the sub-agent."}
                    },
                    "required": ["name", "prompt"],
                    "additionalProperties": false
                }),
                |_args| async { bail!("agent_call is handled by the agent runtime") },
            );
        }

        if runtime.skills_enabled() {
            add_fn(
                self,
                "list_skills",
                "List available skill instructions by name and description.",
                json!({"type": "object", "properties": {}, "additionalProperties": false}),
                {
                    let runtime = runtime.clone();
                    move |_args| {
                        let runtime = runtime.clone();
                        async move {
                            let items: Vec<Value> = runtime
                                .skills
                                .list()
                                .into_iter()
                                .map(|skill| json!({"name": skill.name, "description": skill.description}))
                                .collect();
                            pretty(&items)
                        }
                    }
                },
            );
            add_fn(
                self,
                "read_skill",
                "Load the full instructions of a skill listed by list_skills.",
                json!({
                    "type": "object",
                    "properties": {"name": {"type": "string"}},
                    "required": ["name"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let skill = runtime.skills.get(required_str(&args, "name")?)?;
                            Ok(format!("# Skill: {}\n{}", skill.name, skill.body))
                        }
                    }
                },
            );
        }

        if runtime.automations_enabled() {
            add_fn(
                self,
                "automation_add",
                "Schedule a recurring or one-off prompt in UTC. `schedule` is an object: {\"type\":\"every\",\"seconds\":N}, {\"type\":\"daily\",\"at\":\"HH:MM\"}, {\"type\":\"cron\",\"expr\":\"min hour dom month dow\"}, or {\"type\":\"once\",\"at\":\"YYYY-MM-DD HH:MM\"}.",
                json!({
                    "type": "object",
                    "properties": {
                        "name": {"type": "string"},
                        "prompt": {"type": "string", "description": "Prompt executed by the agent when due."},
                        "schedule": {"type": "object", "description": "Schedule object with type: once|every|daily|cron."},
                        "deliver": {"type": "string", "enum": ["local", "telegram", "none"], "default": "local"},
                        "chat_id": {"type": "integer", "description": "Optional Telegram chat id for delivery."},
                        "session_id": {"type": "string", "description": "Optional dedicated session id."}
                    },
                    "required": ["name", "prompt", "schedule"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let name = required_str(&args, "name")?;
                            let prompt = required_str(&args, "prompt")?;
                            let schedule_value = args.get("schedule").cloned().context("missing `schedule`")?;
                            let schedule: Schedule = serde_json::from_value(schedule_value)
                                .context("invalid schedule object")?;
                            let deliver = args.get("deliver").and_then(Value::as_str).unwrap_or("local");
                            let chat_id = args.get("chat_id").and_then(Value::as_i64);
                            let session_id = args.get("session_id").and_then(Value::as_str).map(ToOwned::to_owned);
                            let item = runtime.automations.add(name, prompt, schedule, deliver, chat_id, session_id)?;
                            pretty(&item)
                        }
                    }
                },
            );
            add_fn(
                self,
                "automation_list",
                "List configured automations with next and last run status.",
                json!({"type": "object", "properties": {}, "additionalProperties": false}),
                {
                    let runtime = runtime.clone();
                    move |_args| {
                        let runtime = runtime.clone();
                        async move { pretty(&runtime.automations.list()) }
                    }
                },
            );
            add_fn(
                self,
                "automation_get",
                "Get one automation by id.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let item = runtime
                                .automations
                                .get(id)
                                .with_context(|| format!("automation `{id}` not found"))?;
                            pretty(&item)
                        }
                    }
                },
            );
            add_fn(
                self,
                "automation_delete",
                "Delete an automation by id.",
                json!({
                    "type": "object",
                    "properties": {"id": {"type": "string"}},
                    "required": ["id"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let removed = runtime.automations.delete(id)?;
                            Ok(if removed {
                                format!("Deleted automation {id}")
                            } else {
                                format!("Automation {id} not found")
                            })
                        }
                    }
                },
            );
            add_fn(
                self,
                "automation_set_enabled",
                "Enable or disable an automation by id.",
                json!({
                    "type": "object",
                    "properties": {
                        "id": {"type": "string"},
                        "enabled": {"type": "boolean"}
                    },
                    "required": ["id", "enabled"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        async move {
                            let id = required_str(&args, "id")?;
                            let enabled = args
                                .get("enabled")
                                .and_then(Value::as_bool)
                                .context("missing boolean `enabled`")?;
                            pretty(&runtime.automations.set_enabled(id, enabled)?)
                        }
                    }
                },
            );
        }

        add_fn(
            self,
            "journal_tail",
            "Read recent audit journal entries (tools, approvals, automations).",
            json!({
                "type": "object",
                "properties": {"limit": {"type": "integer", "default": 20}},
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let limit =
                            args.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
                        pretty(&runtime.journal.tail(limit.clamp(1, 200))?)
                    }
                }
            },
        );

        add_fn(
            self,
            "security_status",
            "Show current approval mode, full-access flag and always-allowed tools.",
            json!({"type": "object", "properties": {}, "additionalProperties": false}),
            {
                let runtime = runtime.clone();
                move |_args| {
                    let runtime = runtime.clone();
                    async move {
                        pretty(&json!({
                            "mode": runtime.policy.mode(),
                            "full_access": runtime.policy.full_access(),
                            "always_allow_tools": runtime.policy.auto_approve_tools(),
                            "blocked_tools": runtime.config.security.blocked_tools,
                        }))
                    }
                }
            },
        );
        add_fn(
            self,
            "security_set_mode",
            "Change approval mode at runtime: ask, auto or readonly.",
            json!({
                "type": "object",
                "properties": {"mode": {"type": "string", "enum": ["ask", "auto", "readonly"]}},
                "required": ["mode"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let mode = required_str(&args, "mode")?;
                        runtime.policy.set_mode(mode)?;
                        Ok(format!("Security mode set to {}", runtime.policy.mode()))
                    }
                }
            },
        );
        add_fn(
            self,
            "security_set_full_access",
            "Enable or disable full access (bypasses approval prompts for most tools).",
            json!({
                "type": "object",
                "properties": {"enabled": {"type": "boolean"}},
                "required": ["enabled"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let enabled = args
                            .get("enabled")
                            .and_then(Value::as_bool)
                            .context("missing boolean `enabled`")?;
                        runtime.policy.set_full_access(enabled)?;
                        Ok(format!(
                            "Full access {}",
                            if enabled { "enabled" } else { "disabled" }
                        ))
                    }
                }
            },
        );
        add_fn(
            self,
            "security_allow_tool",
            "Persistently allow a tool without approval prompts.",
            json!({
                "type": "object",
                "properties": {"tool": {"type": "string"}},
                "required": ["tool"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let tool = required_str(&args, "tool")?;
                        runtime.policy.allow_tool_always(tool)?;
                        Ok(format!("Tool `{tool}` is now always allowed"))
                    }
                }
            },
        );
        add_fn(
            self,
            "security_revoke_tool",
            "Remove a tool from the always-allowed list.",
            json!({
                "type": "object",
                "properties": {"tool": {"type": "string"}},
                "required": ["tool"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let tool = required_str(&args, "tool")?;
                        runtime.policy.revoke_always_allow(tool)?;
                        Ok(format!("Tool `{tool}` requires approval again"))
                    }
                }
            },
        );

        add_fn(
            self,
            "secret_set",
            "Store or replace an encrypted secret in the local vault.",
            json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string"},
                    "value": {"type": "string"}
                },
                "required": ["name", "value"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let name = required_str(&args, "name")?;
                        let value = required_str(&args, "value")?;
                        runtime.secrets.set(name, value)?;
                        Ok(format!("Secret `{}` stored", name.trim()))
                    }
                }
            },
        );
        add_fn(
            self,
            "secret_get",
            "Read a decrypted secret from the local vault.",
            json!({
                "type": "object",
                "properties": {"name": {"type": "string"}},
                "required": ["name"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move { runtime.secrets.get(required_str(&args, "name")?) }
                }
            },
        );
        add_fn(
            self,
            "secret_list",
            "List names of stored secrets (values are not shown).",
            json!({"type": "object", "properties": {}, "additionalProperties": false}),
            {
                let runtime = runtime.clone();
                move |_args| {
                    let runtime = runtime.clone();
                    async move { pretty(&runtime.secrets.list()) }
                }
            },
        );
        add_fn(
            self,
            "secret_delete",
            "Delete a secret from the local vault.",
            json!({
                "type": "object",
                "properties": {"name": {"type": "string"}},
                "required": ["name"],
                "additionalProperties": false
            }),
            {
                let runtime = runtime.clone();
                move |args| {
                    let runtime = runtime.clone();
                    async move {
                        let name = required_str(&args, "name")?;
                        let removed = runtime.secrets.delete(name)?;
                        Ok(if removed {
                            format!("Deleted secret `{}`", name.trim())
                        } else {
                            format!("Secret `{}` not found", name.trim())
                        })
                    }
                }
            },
        );

        if config.transcription.enabled {
            add_fn(
                self,
                "transcribe_audio",
                "Transcribe an audio file inside the workspace using the configured Whisper API or local command.",
                json!({
                    "type": "object",
                    "properties": {"path": {"type": "string", "description": "Workspace-relative audio file path."}},
                    "required": ["path"],
                    "additionalProperties": false
                }),
                {
                    let runtime = runtime.clone();
                    let workspace = workspace.clone();
                    move |args| {
                        let runtime = runtime.clone();
                        let workspace = workspace.clone();
                        async move {
                            let path = workspace.resolve_existing(required_str(&args, "path")?)?;
                            let fallback = runtime.config.resolved_api_key();
                            transcribe_file(&runtime.config.transcription, fallback, &path).await
                        }
                    }
                },
            );
        }

        if config.mcp.enabled && !config.mcp.servers.is_empty() {
            let manager = runtime.mcp().await;
            for spec in manager.specs() {
                let name = spec.name.clone();
                self.insert(Arc::new(McpTool {
                    manager: manager.clone(),
                    spec,
                    exposed_name: name,
                }));
            }
        }

        Ok(())
    }

    fn insert(&mut self, tool: Arc<dyn Tool>) {
        self.tools.insert(tool.spec().name, tool);
    }

    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    pub fn spec_names(&self) -> Vec<&str> {
        self.tools.keys().map(String::as_str).collect()
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools.values().map(|tool| tool.spec()).collect()
    }

    /// Keep only named tools; an empty list keeps the whole registry.
    pub fn filtered(&self, allowed: &[String]) -> Self {
        if allowed.is_empty() {
            return self.clone();
        }
        let allowed: HashSet<&str> = allowed.iter().map(String::as_str).collect();
        let tools = self
            .tools
            .iter()
            .filter(|(name, _)| allowed.contains(name.as_str()))
            .map(|(name, tool)| (name.clone(), tool.clone()))
            .collect();
        Self { tools }
    }

    pub async fn execute(&self, name: &str, args: &Value) -> Result<String> {
        let tool = self
            .tools
            .get(name)
            .ok_or_else(|| anyhow!("unknown or disabled tool `{name}`"))?;
        tool.call(args.clone()).await
    }
}

struct FnTool {
    spec: ToolSpec,
    func: Arc<dyn Fn(Value) -> BoxFuture<'static, Result<String>> + Send + Sync>,
}

#[async_trait]
impl Tool for FnTool {
    fn spec(&self) -> ToolSpec {
        self.spec.clone()
    }

    async fn call(&self, args: Value) -> Result<String> {
        (self.func)(args).await
    }
}

fn add_fn<F, Fut>(
    registry: &mut ToolRegistry,
    name: &str,
    description: &str,
    parameters: Value,
    func: F,
) where
    F: Fn(Value) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<String>> + Send + 'static,
{
    registry.insert(Arc::new(FnTool {
        spec: ToolSpec {
            name: name.to_string(),
            description: description.to_string(),
            parameters,
        },
        func: Arc::new(move |args| Box::pin(func(args))),
    }));
}

struct McpTool {
    manager: Arc<McpManager>,
    spec: ToolSpec,
    exposed_name: String,
}

#[async_trait]
impl Tool for McpTool {
    fn spec(&self) -> ToolSpec {
        self.spec.clone()
    }

    async fn call(&self, args: Value) -> Result<String> {
        self.manager.call(&self.exposed_name, args).await
    }
}

#[derive(Clone)]
struct Workspace {
    root: PathBuf,
    max_read_bytes: usize,
    max_output_bytes: usize,
}

impl Workspace {
    fn new(root: PathBuf, max_read_bytes: usize, max_output_bytes: usize) -> Result<Self> {
        std::fs::create_dir_all(&root)
            .with_context(|| format!("failed to create workspace {}", root.display()))?;
        let root = std::fs::canonicalize(&root)
            .with_context(|| format!("failed to resolve workspace {}", root.display()))?;
        Ok(Self {
            root,
            max_read_bytes: max_read_bytes.max(1),
            max_output_bytes: max_output_bytes.max(1),
        })
    }

    fn from_config(config: &Config) -> Result<Self> {
        Self::new(
            config.tools.resolved_workspace_dir(),
            config.tools.max_read_bytes,
            config.tools.max_output_bytes,
        )
    }

    /// Lexically resolve a workspace-relative path, rejecting absolute paths
    /// and any `..` that would leave the root.
    fn lexical(&self, raw: &str) -> Result<PathBuf> {
        if raw.trim().is_empty() {
            bail!("`path` must not be empty");
        }
        let mut out = self.root.clone();
        for component in Path::new(raw).components() {
            match component {
                Component::Normal(part) => out.push(part),
                Component::CurDir => {}
                Component::ParentDir => {
                    if out == self.root {
                        bail!("path escapes the workspace: {raw}");
                    }
                    out.pop();
                    if !out.starts_with(&self.root) {
                        bail!("path escapes the workspace: {raw}");
                    }
                }
                Component::RootDir | Component::Prefix(_) => {
                    bail!("absolute paths are not allowed; use a path relative to the workspace")
                }
            }
        }
        Ok(out)
    }

    fn ensure_existing_inside(&self, path: &Path, raw: &str) -> Result<PathBuf> {
        let canonical =
            std::fs::canonicalize(path).with_context(|| format!("cannot access `{raw}`"))?;
        if !canonical.starts_with(&self.root) {
            bail!("path escapes the workspace through a symlink: {raw}");
        }
        Ok(canonical)
    }

    fn resolve_existing(&self, raw: &str) -> Result<PathBuf> {
        let lexical = self.lexical(raw)?;
        self.ensure_existing_inside(&lexical, raw)
    }

    /// Resolve a path that may not exist yet, checking the closest existing
    /// ancestor (and any symlink target) so a write can't escape the workspace.
    fn resolve_for_write(&self, raw: &str) -> Result<PathBuf> {
        let lexical = self.lexical(raw)?;
        if std::fs::symlink_metadata(&lexical).is_ok() {
            return self.ensure_existing_inside(&lexical, raw);
        }
        let mut ancestor = lexical.parent();
        while let Some(path) = ancestor {
            if std::fs::symlink_metadata(path).is_ok() {
                self.ensure_existing_inside(path, raw)?;
                break;
            }
            ancestor = path.parent();
        }
        Ok(lexical)
    }

    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

fn required_str<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("missing required string argument `{key}`"))
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn pretty<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(value)?)
}

struct ListDirTool {
    workspace: Workspace,
}

#[async_trait]
impl Tool for ListDirTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "list_dir".into(),
            description:
                "List files and directories inside the workspace. Use relative paths only.".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Directory path relative to the workspace root. Defaults to \".\"."
                    }
                },
                "additionalProperties": false
            }),
        }
    }

    async fn call(&self, args: Value) -> Result<String> {
        let raw = args.get("path").and_then(Value::as_str).unwrap_or(".");
        let dir = self.workspace.resolve_existing(raw)?;
        let meta = fs::metadata(&dir).await?;
        if !meta.is_dir() {
            bail!("`{raw}` is not a directory");
        }
        let mut entries = Vec::new();
        let mut reader = fs::read_dir(&dir).await?;
        while let Some(entry) = reader.next_entry().await? {
            let name = entry.file_name().to_string_lossy().into_owned();
            let file_type = entry.file_type().await?;
            if file_type.is_dir() {
                entries.push(format!("d {name}/"));
            } else if file_type.is_symlink() {
                entries.push(format!("l {name}"));
            } else {
                let len = entry.metadata().await.map(|m| m.len()).unwrap_or(0);
                entries.push(format!("f {name} ({len} bytes)"));
            }
        }
        entries.sort();
        if entries.is_empty() {
            return Ok("(empty directory)".into());
        }
        Ok(truncate_bytes(
            &entries.join("\n"),
            self.workspace.max_output_bytes,
        ))
    }
}

struct ReadFileTool {
    workspace: Workspace,
}

#[async_trait]
impl Tool for ReadFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read_file".into(),
            description:
                "Read a UTF-8 text file from the workspace. Relative paths only; output is capped."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "File path relative to the workspace root."
                    }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        }
    }

    async fn call(&self, args: Value) -> Result<String> {
        let raw = required_str(&args, "path")?;
        let path = self.workspace.resolve_existing(raw)?;
        let meta = fs::metadata(&path).await?;
        if meta.is_dir() {
            bail!("`{raw}` is a directory; use list_dir");
        }
        let limit = self.workspace.max_read_bytes;
        let mut file = fs::File::open(&path)
            .await
            .with_context(|| format!("failed to open `{raw}`"))?;
        let mut buf = Vec::new();
        let mut limited = (&mut file).take(limit as u64 + 1);
        limited
            .read_to_end(&mut buf)
            .await
            .with_context(|| format!("failed to read `{raw}`"))?;
        let truncated = buf.len() > limit;
        if truncated {
            buf.truncate(limit);
        }
        let mut text = String::from_utf8_lossy(&buf).into_owned();
        if truncated {
            text.push_str("\n…[truncated]");
        }
        if text.is_empty() {
            text.push_str("(empty file)");
        }
        Ok(text)
    }
}

struct WriteFileTool {
    workspace: Workspace,
}

#[async_trait]
impl Tool for WriteFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "write_file".into(),
            description:
                "Create or overwrite a UTF-8 text file inside the workspace, creating parent directories as needed."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "File path relative to the workspace root."
                    },
                    "content": {
                        "type": "string",
                        "description": "Complete file content to write."
                    }
                },
                "required": ["path", "content"],
                "additionalProperties": false
            }),
        }
    }

    async fn call(&self, args: Value) -> Result<String> {
        let raw = required_str(&args, "path")?;
        let content = required_str(&args, "content")?;
        let lexical = self.workspace.lexical(raw)?;
        if lexical == self.workspace.root {
            bail!("cannot write to the workspace root itself");
        }

        let target = if std::fs::symlink_metadata(&lexical).is_ok() {
            self.workspace.resolve_for_write(raw)?
        } else {
            let parent = lexical
                .parent()
                .ok_or_else(|| anyhow!("`{raw}` has no parent directory"))?;
            fs::create_dir_all(parent)
                .await
                .with_context(|| format!("failed to create parent directory for `{raw}`"))?;
            let canonical_parent = std::fs::canonicalize(parent)?;
            if !canonical_parent.starts_with(&self.workspace.root) {
                bail!("path escapes the workspace through a symlink: {raw}");
            }
            let name = lexical
                .file_name()
                .ok_or_else(|| anyhow!("`{raw}` has no file name"))?;
            canonical_parent.join(name)
        };

        fs::write(&target, content.as_bytes())
            .await
            .with_context(|| format!("failed to write `{raw}`"))?;
        Ok(format!(
            "Wrote {} bytes to {}",
            content.len(),
            self.workspace.relative(&target)
        ))
    }
}

struct CodexExecTool {
    workspace: Workspace,
    timeout_secs: u64,
}

#[async_trait]
impl Tool for CodexExecTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "codex_exec".into(),
            description:
                "Delegate a coding, refactoring, or debugging task to the local OpenAI Codex CLI (`codex exec`) inside the workspace. Requires `@openai/codex` installed and signed in (`codex login` or OPENAI_API_KEY)."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "prompt": {
                        "type": "string",
                        "description": "Clear engineering task description for OpenAI Codex."
                    },
                    "model": {
                        "type": "string",
                        "description": "Optional Codex model override (e.g. gpt-5.3-codex, gpt-5.2-codex, codex-mini-latest)."
                    },
                    "sandbox": {
                        "type": "string",
                        "enum": ["read-only", "workspace-write"],
                        "description": "Codex sandbox mode. Defaults to workspace-write."
                    }
                },
                "required": ["prompt"],
                "additionalProperties": false
            }),
        }
    }

    async fn call(&self, args: Value) -> Result<String> {
        use tokio::io::AsyncWriteExt;

        let prompt = required_str(&args, "prompt")?;
        if prompt.trim().is_empty() {
            bail!("`prompt` must not be empty");
        }
        let model = args
            .get("model")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let sandbox = match args.get("sandbox").and_then(Value::as_str) {
            Some("read-only") => "read-only",
            _ => "workspace-write",
        };

        let out_file = std::env::temp_dir().join(format!(
            "dictator-codex-tool-{}.txt",
            uuid::Uuid::new_v4().simple()
        ));

        let mut cmd = crate::llm::codex::codex_command();
        cmd.arg("exec")
            .arg("--skip-git-repo-check")
            .arg("--sandbox")
            .arg(sandbox)
            .arg("--output-last-message")
            .arg(&out_file);
        if let Some(m) = model {
            cmd.arg("-m").arg(m);
        }
        cmd.arg("-")
            .current_dir(&self.workspace.root)
            .env("DICTATOR_WORKSPACE", &self.workspace.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd.spawn().context(
            "failed to start `codex` CLI — install `@openai/codex` and sign in with `codex login`",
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
                return Err(err).context("failed to wait for `codex` process");
            }
            Err(_) => {
                let _ = std::fs::remove_file(&out_file);
                bail!("`codex_exec` timed out after {} seconds", self.timeout_secs);
            }
        };

        let last_msg = std::fs::read_to_string(&out_file).ok();
        let _ = std::fs::remove_file(&out_file);

        let mut result = String::new();
        match output.status.code() {
            Some(code) => result.push_str(&format!("exit_code: {code}\n")),
            None => result.push_str("exit_code: terminated by signal\n"),
        }
        if let Some(msg) = last_msg.filter(|s| !s.trim().is_empty()) {
            result.push_str("codex_summary:\n");
            result.push_str(msg.trim());
            result.push('\n');
        } else if !output.stdout.is_empty() {
            result.push_str("stdout:\n");
            result.push_str(&String::from_utf8_lossy(&output.stdout));
            if !result.ends_with('\n') {
                result.push('\n');
            }
        }
        if !output.status.success() && !output.stderr.is_empty() {
            result.push_str("stderr:\n");
            result.push_str(&String::from_utf8_lossy(&output.stderr));
        }
        Ok(truncate_bytes(&result, self.workspace.max_output_bytes))
    }
}

struct ShellTool {
    workspace: Workspace,
    timeout_secs: u64,
}

#[async_trait]
impl Tool for ShellTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "shell".into(),
            description:
                "Run a shell command in the workspace directory with the current user's permissions. Returns exit code, stdout and stderr. Disabled unless tools.shell=true."
                    .into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "Command line passed to `sh -c` on Unix or `cmd /C` on Windows."
                    }
                },
                "required": ["command"],
                "additionalProperties": false
            }),
        }
    }

    async fn call(&self, args: Value) -> Result<String> {
        let command = required_str(&args, "command")?;
        if command.trim().is_empty() {
            bail!("`command` must not be empty");
        }

        let mut cmd = shell_command(command);
        cmd.current_dir(&self.workspace.root)
            .env("DICTATOR_WORKSPACE", &self.workspace.root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let child = cmd.spawn().context("failed to start shell process")?;
        let output = match tokio::time::timeout(
            Duration::from_secs(self.timeout_secs),
            child.wait_with_output(),
        )
        .await
        {
            Ok(Ok(output)) => output,
            Ok(Err(err)) => return Err(err).context("failed to wait for shell process"),
            Err(_) => bail!("command timed out after {} seconds", self.timeout_secs),
        };

        let mut result = String::new();
        match output.status.code() {
            Some(code) => result.push_str(&format!("exit_code: {code}\n")),
            None => result.push_str("exit_code: terminated by signal\n"),
        }
        if !output.stdout.is_empty() {
            result.push_str("stdout:\n");
            result.push_str(&String::from_utf8_lossy(&output.stdout));
            if !result.ends_with('\n') {
                result.push('\n');
            }
        }
        if !output.stderr.is_empty() {
            result.push_str("stderr:\n");
            result.push_str(&String::from_utf8_lossy(&output.stderr));
            if !result.ends_with('\n') {
                result.push('\n');
            }
        }
        if output.stdout.is_empty() && output.stderr.is_empty() {
            result.push_str("(no output)\n");
        }
        Ok(truncate_bytes(&result, self.workspace.max_output_bytes))
    }
}

fn shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        // `cmd.exe` parses its own quoting rules; raw_arg keeps quoted paths and
        // operators intact instead of CRT-escaping embedded quotes.
        let mut cmd = Command::new("cmd");
        cmd.raw_arg(format!("/C {command}"));
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config(dir: &Path) -> Config {
        let mut cfg = Config::default();
        cfg.tools.workspace_dir = Some(dir.to_path_buf());
        cfg
    }

    #[tokio::test]
    async fn file_tools_work_inside_workspace() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("ws");
        let cfg = test_config(&workspace);
        let registry = ToolRegistry::from_config(&cfg).unwrap();
        let names = registry.spec_names();
        for expected in [
            "list_dir",
            "read_file",
            "write_file",
            "edit_file",
            "search_files",
        ] {
            assert!(names.contains(&expected), "missing {expected}");
        }

        let out = registry
            .execute(
                "write_file",
                &json!({"path": "notes/hello.txt", "content": "привет"}),
            )
            .await
            .unwrap();
        assert!(out.contains("Wrote"));

        let out = registry
            .execute("read_file", &json!({"path": "notes/hello.txt"}))
            .await
            .unwrap();
        assert_eq!(out, "привет");

        let out = registry
            .execute(
                "edit_file",
                &json!({"path": "notes/hello.txt", "old_string": "привет", "new_string": "пока"}),
            )
            .await
            .unwrap();
        assert!(out.contains("Replaced 1"));
        assert_eq!(
            registry
                .execute("read_file", &json!({"path": "notes/hello.txt"}))
                .await
                .unwrap(),
            "пока"
        );

        let out = registry.execute("list_dir", &json!({})).await.unwrap();
        assert!(out.contains("d notes/"));

        let out = registry
            .execute(
                "search_files",
                &json!({"query": "пока", "pattern": "**/*.txt"}),
            )
            .await
            .unwrap();
        assert!(out.contains("notes/hello.txt:1"));
    }

    #[tokio::test]
    async fn path_traversal_and_absolute_paths_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("ws");
        let cfg = test_config(&workspace);
        let registry = ToolRegistry::from_config(&cfg).unwrap();

        let err = registry
            .execute(
                "write_file",
                &json!({"path": "../../escape.txt", "content": "x"}),
            )
            .await
            .unwrap_err();
        assert!(err.to_string().contains("escapes"));

        let err = registry
            .execute("read_file", &json!({"path": "/etc/passwd"}))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("absolute"));

        assert!(!dir.path().join("escape.txt").exists());
    }

    #[tokio::test]
    async fn shell_is_disabled_by_default_and_works_when_enabled() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("ws");
        let cfg = test_config(&workspace);
        let registry = ToolRegistry::from_config(&cfg).unwrap();
        assert!(registry
            .execute("shell", &json!({"command": "echo hi"}))
            .await
            .is_err());

        let mut cfg = test_config(&workspace);
        cfg.tools.shell = true;
        let registry = ToolRegistry::from_config(&cfg).unwrap();
        let out = registry
            .execute("shell", &json!({"command": "echo hi"}))
            .await
            .unwrap();
        assert!(out.contains("exit_code: 0"));
        assert!(out.contains("hi"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn symlink_escape_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let workspace = dir.path().join("ws");
        std::fs::create_dir_all(&workspace).unwrap();
        let outside = dir.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, workspace.join("link")).unwrap();

        let cfg = test_config(&workspace);
        let registry = ToolRegistry::from_config(&cfg).unwrap();
        assert!(registry
            .execute(
                "write_file",
                &json!({"path": "link/evil.txt", "content": "x"})
            )
            .await
            .is_err());
        assert!(!outside.join("evil.txt").exists());
    }

    #[tokio::test]
    async fn runtime_tools_cover_persistent_services() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = test_config(&dir.path().join("ws"));
        cfg.tools.web = false;
        cfg.api_key = Some("test-key".into());
        let runtime = Runtime::load_in(cfg.clone(), dir.path().join("data")).unwrap();
        let skill_dir = runtime.data_dir.join("skills").join("demo");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("SKILL.md"),
            "---\ndescription: Demo skill\n---\nDo the demo.",
        )
        .unwrap();

        let registry = ToolRegistry::from_runtime(runtime.clone()).await.unwrap();
        let names = registry.spec_names();
        for expected in [
            "memory_add",
            "task_add",
            "agent_upsert",
            "agent_call",
            "automation_add",
            "secret_set",
            "security_status",
            "transcribe_audio",
            "read_skill",
            "journal_tail",
            "time_now",
        ] {
            assert!(names.contains(&expected), "missing {expected}");
        }

        registry
            .execute(
                "memory_add",
                &json!({"text": "Люблю Rust", "tags": ["prefs"]}),
            )
            .await
            .unwrap();
        let listed = registry
            .execute("memory_search", &json!({"query": "rust"}))
            .await
            .unwrap();
        assert!(listed.contains("Люблю Rust"));

        registry
            .execute("task_add", &json!({"title": "Проверить релиз"}))
            .await
            .unwrap();
        let tasks = registry
            .execute("task_list", &json!({"status": "todo"}))
            .await
            .unwrap();
        assert!(tasks.contains("Проверить релиз"));

        registry
            .execute(
                "agent_upsert",
                &json!({"name": "helper", "system_prompt": "Ты помощник."}),
            )
            .await
            .unwrap();
        let agents = registry.execute("agent_list", &json!({})).await.unwrap();
        assert!(agents.contains("helper"));

        registry
            .execute(
                "automation_add",
                &json!({
                    "name": "ping",
                    "prompt": "Say ping",
                    "schedule": {"type": "every", "seconds": 3600},
                    "deliver": "none"
                }),
            )
            .await
            .unwrap();
        let automations = registry
            .execute("automation_list", &json!({}))
            .await
            .unwrap();
        assert!(automations.contains("ping"));

        registry
            .execute(
                "secret_set",
                &json!({"name": "api", "value": "super-secret"}),
            )
            .await
            .unwrap();
        let secret = registry
            .execute("secret_get", &json!({"name": "api"}))
            .await
            .unwrap();
        assert_eq!(secret, "super-secret");
        let secret_names = registry.execute("secret_list", &json!({})).await.unwrap();
        assert!(secret_names.contains("api"));
        assert!(!secret_names.contains("super-secret"));

        let skill = registry
            .execute("read_skill", &json!({"name": "demo"}))
            .await
            .unwrap();
        assert!(skill.contains("Do the demo."));

        let security = registry
            .execute("security_status", &json!({}))
            .await
            .unwrap();
        assert!(security.contains("always_allow_tools"));
    }

    #[tokio::test]
    async fn disabled_tools_produce_empty_registry() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = test_config(dir.path());
        cfg.tools.enabled = false;
        let registry = ToolRegistry::from_config(&cfg).unwrap();
        assert!(registry.is_empty());
        assert!(registry.specs().is_empty());
    }
}
