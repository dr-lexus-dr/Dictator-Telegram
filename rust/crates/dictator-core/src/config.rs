use crate::paths;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const EXAMPLE_CONFIG: &str = include_str!("../../../config.example.toml");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Openai,
    Codex,
    Openrouter,
    Anthropic,
    Ollama,
}

impl Provider {
    pub fn parse(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "openai" => Ok(Provider::Openai),
            "codex" | "openai-codex" => Ok(Provider::Codex),
            "openrouter" => Ok(Provider::Openrouter),
            "anthropic" | "claude" => Ok(Provider::Anthropic),
            "ollama" => Ok(Provider::Ollama),
            other => bail!(
                "unknown provider '{other}' (expected openai, codex, openrouter, anthropic or ollama)"
            ),
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Provider::Openai => "https://api.openai.com/v1",
            Provider::Codex => "https://api.openai.com/v1",
            Provider::Openrouter => "https://openrouter.ai/api/v1",
            Provider::Anthropic => "https://api.anthropic.com/v1",
            Provider::Ollama => "http://127.0.0.1:11434/v1",
        }
    }

    pub fn default_api_key_env(self) -> Option<&'static str> {
        match self {
            Provider::Openai => Some("OPENAI_API_KEY"),
            Provider::Codex => Some("OPENAI_API_KEY"),
            Provider::Openrouter => Some("OPENROUTER_API_KEY"),
            Provider::Anthropic => Some("ANTHROPIC_API_KEY"),
            Provider::Ollama => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Openai => "openai",
            Provider::Codex => "codex",
            Provider::Openrouter => "openrouter",
            Provider::Anthropic => "anthropic",
            Provider::Ollama => "ollama",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Provider::Openai => "OpenAI",
            Provider::Codex => "OpenAI Codex",
            Provider::Openrouter => "OpenRouter",
            Provider::Anthropic => "Anthropic",
            Provider::Ollama => "Ollama (Local)",
        }
    }

    pub fn all() -> &'static [Provider] {
        &[
            Provider::Openai,
            Provider::Codex,
            Provider::Openrouter,
            Provider::Anthropic,
            Provider::Ollama,
        ]
    }

    pub fn suggested_models(self) -> &'static [&'static str] {
        match self {
            Provider::Openai => &[
                "gpt-4o",
                "gpt-4o-mini",
                "gpt-4.1",
                "gpt-4.1-mini",
                "o3-mini",
            ],
            Provider::Codex => &[
                "gpt-5.3-codex",
                "gpt-5.2-codex",
                "gpt-5.1-codex",
                "gpt-5-codex",
                "codex-mini-latest",
                "o4-mini",
            ],
            Provider::Openrouter => &[
                "anthropic/claude-sonnet-4",
                "openai/gpt-4o",
                "openai/gpt-4o-mini",
                "google/gemini-2.5-pro",
                "deepseek/deepseek-r1",
            ],
            Provider::Anthropic => &[
                "claude-sonnet-4-20250514",
                "claude-3-7-sonnet-latest",
                "claude-3-5-haiku-latest",
            ],
            Provider::Ollama => &["llama3.2", "llama3.1", "qwen2.5:7b", "deepseek-r1:8b"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TelegramConfig {
    /// Whether the Telegram remote-control bot should start automatically with the daemon/GUI.
    pub enabled: bool,
    /// Environment variable that holds the Bot API token.
    pub token_env: String,
    /// Optional token directly in the config file. Prefer `token_env`.
    pub bot_token: Option<String>,
    /// Telegram user id allowed to talk to the bot. If absent, pair with `/pair <code>`.
    pub owner_id: Option<i64>,
    /// Allow non-private chats. Off by default: the bot is a personal assistant.
    pub allow_groups: bool,
    pub pairing_ttl_secs: u64,
    pub poll_timeout_secs: u64,
    /// Bot API base, mostly for tests or a self-hosted Bot API server.
    pub api_base: Option<String>,
    /// Chat IDs or `@usernames` that the agent is never allowed to read or message.
    pub blocked_chats: Vec<String>,
}

impl Default for TelegramConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            token_env: "DICTATOR_TELEGRAM_BOT_TOKEN".to_string(),
            bot_token: None,
            owner_id: None,
            allow_groups: false,
            pairing_ttl_secs: 600,
            poll_timeout_secs: 30,
            api_base: None,
            blocked_chats: Vec::new(),
        }
    }
}

impl TelegramConfig {
    pub fn resolved_token(&self) -> Option<String> {
        if let Ok(v) = env::var(&self.token_env) {
            let v = v.trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
        self.bot_token
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned)
    }

    /// Describes where a token would come from, for `doctor`.
    pub fn token_source(&self) -> Option<String> {
        if env::var(&self.token_env)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
        {
            return Some(format!("env {}", self.token_env));
        }
        self.bot_token
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|_| "config bot_token".to_string())
    }

    pub fn api_base(&self) -> &str {
        self.api_base
            .as_deref()
            .unwrap_or("https://api.telegram.org")
            .trim_end_matches('/')
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentConfig {
    pub max_iterations: usize,
    pub max_history_messages: usize,
    pub max_tokens: u32,
    pub temperature: Option<f32>,
    pub request_timeout_secs: u64,
    /// Maximum nesting depth for sub-agent calls.
    pub max_depth: u8,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            max_iterations: 8,
            max_history_messages: 40,
            max_tokens: 2048,
            temperature: None,
            request_timeout_secs: 120,
            max_depth: 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolsConfig {
    pub enabled: bool,
    pub files: bool,
    pub editing: bool,
    pub shell: bool,
    pub codex: bool,
    pub web: bool,
    pub memory: bool,
    pub tasks: bool,
    pub agents: bool,
    pub skills: bool,
    pub workspace_dir: Option<PathBuf>,
    pub shell_timeout_secs: u64,
    pub max_output_bytes: usize,
    pub max_read_bytes: usize,
    pub web_fetch_max_bytes: usize,
    pub web_timeout_secs: u64,
    pub web_search_url: Option<String>,
    pub allow_private_urls: bool,
}

impl Default for ToolsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            files: true,
            editing: true,
            shell: false,
            codex: true,
            web: true,
            memory: true,
            tasks: true,
            agents: true,
            skills: true,
            workspace_dir: None,
            shell_timeout_secs: 60,
            max_output_bytes: 30_000,
            max_read_bytes: 200_000,
            web_fetch_max_bytes: 1_000_000,
            web_timeout_secs: 30,
            web_search_url: None,
            allow_private_urls: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryConfig {
    pub enabled: bool,
    pub max_items: usize,
    /// Optional remote/local neural embedding model (e.g. `text-embedding-3-small` or
    /// Ollama `nomic-embed-text`). When `None`, uses built-in offline 256-dim vectors.
    pub embedding_model: Option<String>,
    /// Optional custom `/embeddings` base URL; falls back to the active provider's base URL.
    pub embedding_base_url: Option<String>,
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_items: 500,
            embedding_model: None,
            embedding_base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TasksConfig {
    pub enabled: bool,
}

impl Default for TasksConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentsConfig {
    pub enabled: bool,
}

impl Default for AgentsConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SkillsConfig {
    pub enabled: bool,
    /// Extra directories with skill folders (`<dir>/<name>/SKILL.md`).
    pub dirs: Vec<PathBuf>,
    pub max_skill_bytes: usize,
}

impl Default for SkillsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dirs: Vec::new(),
            max_skill_bytes: 64_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationsConfig {
    pub enabled: bool,
    pub tick_secs: u64,
}

impl Default for AutomationsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            tick_secs: 20,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TranscriptionConfig {
    pub enabled: bool,
    /// `openai` (OpenAI-compatible `/audio/transcriptions`), `whisper_rs` (built-in offline GGML), or `local` (external CLI).
    pub provider: String,
    pub model: String,
    /// Filename of the downloaded GGML model inside `<data_dir>/models` when `provider = "whisper_rs"`.
    pub offline_model: String,
    /// Optional language code (`auto`, `en`, `ru`, etc.) passed to offline whisper-rs.
    pub language: Option<String>,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub api_key: Option<String>,
    /// External command for provider = "local"; `{input}` is replaced by the file path.
    pub local_command: Option<String>,
    pub timeout_secs: u64,
    pub max_bytes: usize,
}

impl Default for TranscriptionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            provider: "openai".into(),
            model: "whisper-1".into(),
            offline_model: "ggml-base.bin".into(),
            language: None,
            base_url: None,
            api_key_env: None,
            api_key: None,
            local_command: None,
            timeout_secs: 180,
            max_bytes: 25 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SandboxConfig {
    /// Enforce OS-native kernel isolation (`Landlock LSM` / `bwrap` on Linux,
    /// `Job Objects + UI Restrictions` on Windows) for agent subprocesses.
    pub enabled: bool,
    /// `auto` (recommended: Linux Landlock LSM / Windows Job Object), `landlock`, `bwrap`, or `off`.
    pub backend: String,
    /// Per-process memory limit in megabytes (enforced via Win32 Job Object on Windows).
    pub memory_limit_mb: u64,
    /// Maximum active processes inside the sandboxed process tree.
    pub max_processes: u32,
    /// Strip sensitive API keys, bot tokens, and cloud secrets from child process environments.
    pub scrub_env_secrets: bool,
    /// Allow network access inside `bwrap` sandboxes (`false` adds `--unshare-net`).
    pub allow_network: bool,
    /// Additional host paths granted read-only access inside the Linux sandbox.
    pub extra_read_paths: Vec<PathBuf>,
    /// Additional host paths granted read-write access inside the Linux sandbox.
    pub extra_write_paths: Vec<PathBuf>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: "auto".into(),
            memory_limit_mb: 1024,
            max_processes: 64,
            scrub_env_secrets: true,
            allow_network: true,
            extra_read_paths: Vec::new(),
            extra_write_paths: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityConfig {
    /// `ask` (approve risky tools), `auto` (allow risky tools) or `readonly`.
    pub approval_mode: String,
    pub full_access: bool,
    pub blocked_tools: Vec<String>,
    /// Ordered policy rules; first matching rule wins.
    pub rules: Vec<PolicyRuleConfig>,
    /// Native OS kernel sandbox configuration (no VM required).
    pub sandbox: SandboxConfig,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            approval_mode: "ask".into(),
            full_access: false,
            blocked_tools: Vec::new(),
            rules: Vec::new(),
            sandbox: SandboxConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PolicyRuleConfig {
    /// Glob over the tool name, e.g. `shell`, `mcp__*`.
    pub tool: String,
    /// Optional substring that must appear in the serialized arguments.
    #[serde(default)]
    pub arg_contains: Option<String>,
    /// `allow`, `ask` or `deny`.
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApiConfig {
    pub enabled: bool,
    pub bind: String,
    pub token_env: String,
    pub token: Option<String>,
    /// When no token is configured, only accept loopback clients.
    pub allow_unauthenticated_loopback: bool,
    /// Serve native Unix domain socket IPC (`0600`) alongside loopback HTTP for `tdesktop`.
    pub ipc_enabled: bool,
    /// Optional custom Unix domain socket path. Defaults to `$XDG_RUNTIME_DIR/dictator.sock`
    /// (or `<data_dir>/dictator.sock` if `XDG_RUNTIME_DIR` is unset).
    pub ipc_socket: Option<String>,
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bind: "127.0.0.1:8787".into(),
            token_env: "DICTATOR_API_TOKEN".into(),
            token: None,
            allow_unauthenticated_loopback: true,
            ipc_enabled: true,
            ipc_socket: None,
        }
    }
}

impl ApiConfig {
    pub fn resolved_token(&self) -> Option<String> {
        if let Ok(value) = env::var(&self.token_env) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
        self.token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(ToOwned::to_owned)
    }

    pub fn resolved_ipc_socket(&self, data_dir: &Path) -> PathBuf {
        if let Some(custom) = self
            .ipc_socket
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
        {
            return PathBuf::from(custom);
        }
        if let Ok(runtime_dir) = env::var("XDG_RUNTIME_DIR") {
            let trimmed = runtime_dir.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("dictator.sock");
            }
        }
        data_dir.join("dictator.sock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct McpConfig {
    pub enabled: bool,
    pub servers: Vec<McpServerConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: std::collections::BTreeMap<String, String>,
    pub enabled: bool,
    pub timeout_secs: u64,
}

impl Default for McpServerConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            command: String::new(),
            args: Vec::new(),
            env: std::collections::BTreeMap::new(),
            enabled: true,
            timeout_secs: 30,
        }
    }
}

impl ToolsConfig {
    pub fn resolved_workspace_dir(&self) -> PathBuf {
        self.workspace_dir
            .clone()
            .unwrap_or_else(paths::default_workspace_dir)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DictationConfig {
    pub enabled: bool,
    pub shortcut: String,
    /// `hold` or `tap`.
    pub mode: String,
    /// `auto`, `en`, `ru`, `uk`, `de`, `fr`, `es`, etc.
    pub language: String,
    pub clean_up_with_ai: bool,
    pub vocabulary: String,
    pub microphone: String,
    pub sounds: bool,
    pub sound_volume: f32,
    /// `top` or `bottom`.
    pub hud_position: String,
    pub copy_only: bool,
    pub restore_clipboard: bool,
    pub history_limit: usize,
}

impl Default for DictationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            shortcut: "Ctrl+Shift+Space".to_string(),
            mode: "tap".to_string(),
            language: "auto".to_string(),
            clean_up_with_ai: true,
            vocabulary: String::new(),
            microphone: "System Default".to_string(),
            sounds: true,
            sound_volume: 0.5,
            hud_position: "top".to_string(),
            copy_only: false,
            restore_clipboard: true,
            history_limit: 50,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// `dark` or `light`.
    pub theme: String,
    /// Exact Dictator monochrome aesthetic (`true`) vs colorful section accents (`false`).
    pub monochrome: bool,
    /// `en` or `ru`.
    pub language: String,
    /// Apple HIG Reduce Motion accessibility toggle (disables springs & continuous rotation).
    pub reduce_motion: bool,
    /// Auto-speak AI assistant replies via TTS ("Pocket Jarvis" voice output).
    pub voice_replies: bool,
    /// `system` (offline OS speech synthesis) or `openai` (`/audio/speech`).
    pub tts_provider: String,
    /// OpenAI TTS voice (`alloy`, `echo`, `fable`, `onyx`, `nova`, `shimmer`).
    pub tts_voice: String,
    pub open_at_login: bool,
    pub keep_awake: bool,
    pub tray_only: bool,
    pub auto_speed: bool,
    pub fast_model: String,
    pub review_reports: bool,
    pub daily_request_limit: u32,
    pub auto_check_updates: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            monochrome: false,
            language: "en".to_string(),
            reduce_motion: false,
            voice_replies: false,
            tts_provider: "system".to_string(),
            tts_voice: "onyx".to_string(),
            open_at_login: false,
            keep_awake: false,
            tray_only: false,
            auto_speed: true,
            fast_model: "gpt-4o-mini".to_string(),
            review_reports: false,
            daily_request_limit: 0,
            auto_check_updates: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub provider: Provider,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub api_key: Option<String>,
    pub system_prompt: Option<String>,
    pub telegram: TelegramConfig,
    pub agent: AgentConfig,
    pub tools: ToolsConfig,
    pub memory: MemoryConfig,
    pub tasks: TasksConfig,
    pub agents: AgentsConfig,
    pub skills: SkillsConfig,
    pub automations: AutomationsConfig,
    pub transcription: TranscriptionConfig,
    pub security: SecurityConfig,
    pub api: ApiConfig,
    pub mcp: McpConfig,
    pub dictation: DictationConfig,
    pub ui: UiConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            provider: Provider::Openai,
            model: "gpt-4o-mini".to_string(),
            base_url: None,
            api_key_env: None,
            api_key: None,
            system_prompt: None,
            telegram: TelegramConfig::default(),
            agent: AgentConfig::default(),
            tools: ToolsConfig::default(),
            memory: MemoryConfig::default(),
            tasks: TasksConfig::default(),
            agents: AgentsConfig::default(),
            skills: SkillsConfig::default(),
            automations: AutomationsConfig::default(),
            transcription: TranscriptionConfig::default(),
            security: SecurityConfig::default(),
            api: ApiConfig::default(),
            mcp: McpConfig::default(),
            dictation: DictationConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .with_context(|| format!("failed to read config {}", path.display()))?;
        let cfg: Config = toml::from_str(&raw)
            .with_context(|| format!("failed to parse config {}", path.display()))?;
        Ok(cfg)
    }

    pub fn load_effective(path: &Path) -> Result<Self> {
        let mut cfg = Self::load(path)?;
        cfg.apply_env_overrides()?;
        Ok(cfg)
    }

    pub fn apply_env_overrides(&mut self) -> Result<()> {
        if let Ok(v) = env::var("DICTATOR_PROVIDER") {
            if !v.trim().is_empty() {
                self.provider = Provider::parse(&v)?;
            }
        }
        if let Ok(v) = env::var("DICTATOR_MODEL") {
            if !v.trim().is_empty() {
                self.model = v.trim().to_string();
            }
        }
        if let Ok(v) = env::var("DICTATOR_BASE_URL") {
            if !v.trim().is_empty() {
                self.base_url = Some(v.trim().to_string());
            }
        }
        if let Ok(v) = env::var("DICTATOR_WORKSPACE") {
            if !v.trim().is_empty() {
                self.tools.workspace_dir = Some(PathBuf::from(v));
            }
        }
        if let Ok(v) = env::var("DICTATOR_OWNER_ID") {
            if let Ok(id) = v.trim().parse::<i64>() {
                self.telegram.owner_id = Some(id);
            }
        }
        if let Ok(v) = env::var("DICTATOR_API_BIND") {
            if !v.trim().is_empty() {
                self.api.bind = v.trim().to_string();
            }
        }
        if let Ok(v) = env::var("DICTATOR_APPROVAL_MODE") {
            if !v.trim().is_empty() {
                self.security.approval_mode = v.trim().to_ascii_lowercase();
            }
        }
        Ok(())
    }

    pub fn resolved_base_url(&self) -> String {
        self.base_url
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| self.provider.default_base_url())
            .trim_end_matches('/')
            .to_string()
    }

    pub fn api_key_env_name(&self) -> Option<String> {
        self.api_key_env
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned)
            .or_else(|| self.provider.default_api_key_env().map(ToOwned::to_owned))
    }

    pub fn resolved_api_key(&self) -> Option<String> {
        if let Ok(v) = env::var("DICTATOR_API_KEY") {
            let v = v.trim().to_string();
            if !v.is_empty() {
                return Some(v);
            }
        }
        if let Some(name) = self.api_key_env_name() {
            if let Ok(v) = env::var(&name) {
                let v = v.trim().to_string();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned)
    }

    pub fn api_key_source(&self) -> Option<String> {
        if env::var("DICTATOR_API_KEY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
        {
            return Some("env DICTATOR_API_KEY".to_string());
        }
        if let Some(name) = self.api_key_env_name() {
            if env::var(&name)
                .map(|v| !v.trim().is_empty())
                .unwrap_or(false)
            {
                return Some(format!("env {name}"));
            }
        }
        self.api_key
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|_| "config api_key".to_string())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let rendered =
            toml::to_string_pretty(self).context("failed to serialize config to TOML")?;
        paths::write_atomic(path, rendered.as_bytes())?;
        Ok(())
    }

    pub fn write_example(path: &Path, force: bool) -> Result<()> {
        if path.exists() && !force {
            bail!(
                "config already exists at {} (use --force to overwrite)",
                path.display()
            );
        }
        paths::write_atomic(path, EXAMPLE_CONFIG.as_bytes())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let cfg: Config = toml::from_str(EXAMPLE_CONFIG).expect("example config must parse");
        assert_eq!(cfg.provider, Provider::Openai);
        assert_eq!(cfg.model, "gpt-4o-mini");
        assert!(cfg.tools.files);
        assert!(!cfg.tools.shell);
    }

    #[test]
    fn partial_sections_use_defaults() {
        let cfg: Config = toml::from_str(
            r#"
            provider = "ollama"
            model = "qwen2.5:7b"
            [tools]
            shell = true
            "#,
        )
        .unwrap();
        assert_eq!(cfg.provider, Provider::Ollama);
        assert!(cfg.tools.enabled);
        assert!(cfg.tools.files);
        assert!(cfg.tools.shell);
        assert_eq!(cfg.agent.max_iterations, 8);
        assert_eq!(cfg.tools.max_output_bytes, 30_000);
    }

    #[test]
    fn missing_config_file_is_default() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config::load(&dir.path().join("nope.toml")).unwrap();
        assert_eq!(cfg.model, "gpt-4o-mini");
    }

    #[test]
    fn provider_urls_and_keys() {
        assert_eq!(
            Provider::Anthropic.default_base_url(),
            "https://api.anthropic.com/v1"
        );
        assert_eq!(Provider::Ollama.default_api_key_env(), None);
        assert_eq!(
            Provider::Openrouter.default_api_key_env(),
            Some("OPENROUTER_API_KEY")
        );
    }

    #[test]
    fn overrides_trim_trailing_slash() {
        let cfg = Config {
            base_url: Some("http://localhost:8000/v1/".into()),
            ..Config::default()
        };
        assert_eq!(cfg.resolved_base_url(), "http://localhost:8000/v1");
    }
}
