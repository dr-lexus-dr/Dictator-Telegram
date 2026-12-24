use crate::config::SecurityConfig;
use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use globset::GlobBuilder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

impl Decision {
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "allow" | "always" => Ok(Self::Allow),
            "ask" | "approve" => Ok(Self::Ask),
            "deny" | "block" => Ok(Self::Deny),
            other => bail!("unknown policy action '{other}' (expected allow, ask or deny)"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Ask => "ask",
            Self::Deny => "deny",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApprovalRequest {
    pub tool: String,
    pub arguments: Value,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalOutcome {
    Allow,
    Deny,
}

#[async_trait]
pub trait Approver: Send + Sync {
    async fn approve(&self, request: &ApprovalRequest) -> ApprovalOutcome;
}

pub struct AllowAll;
pub struct DenyAll;

#[async_trait]
impl Approver for AllowAll {
    async fn approve(&self, _request: &ApprovalRequest) -> ApprovalOutcome {
        ApprovalOutcome::Allow
    }
}

#[async_trait]
impl Approver for DenyAll {
    async fn approve(&self, _request: &ApprovalRequest) -> ApprovalOutcome {
        ApprovalOutcome::Deny
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SecurityState {
    #[serde(default)]
    full_access: bool,
    #[serde(default)]
    always_allow_tools: Vec<String>,
    #[serde(default)]
    approval_mode: Option<String>,
}

/// Persistent runtime security settings layered over the config policy.
#[derive(Clone)]
pub struct PolicyHandle {
    config: SecurityConfig,
    state: Arc<RwLock<SecurityState>>,
    path: Option<PathBuf>,
}

impl PolicyHandle {
    pub fn load(config: &SecurityConfig, path: Option<PathBuf>) -> Result<Self> {
        let mut state = match &path {
            Some(path) if path.exists() => {
                let raw = fs::read(path)
                    .with_context(|| format!("failed to read security state {}", path.display()))?;
                serde_json::from_slice(&raw)
                    .with_context(|| format!("failed to parse security state {}", path.display()))?
            }
            _ => SecurityState {
                full_access: config.full_access,
                always_allow_tools: Vec::new(),
                approval_mode: None,
            },
        };
        if config.full_access {
            state.full_access = true;
        }
        Ok(Self {
            config: config.clone(),
            state: Arc::new(RwLock::new(state)),
            path,
        })
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn full_access(&self) -> bool {
        self.read().full_access
    }

    pub fn auto_approve_tools(&self) -> Vec<String> {
        self.read().always_allow_tools.clone()
    }

    pub fn mode(&self) -> String {
        self.read()
            .approval_mode
            .filter(|mode| !mode.trim().is_empty())
            .unwrap_or_else(|| self.config.approval_mode.trim().to_ascii_lowercase())
    }

    pub fn set_full_access(&self, enabled: bool) -> Result<()> {
        self.mutate(|state| state.full_access = enabled)
    }

    pub fn set_mode(&self, mode: &str) -> Result<()> {
        let mode = mode.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "ask" | "auto" | "readonly") {
            bail!("unknown security mode '{mode}' (expected ask, auto or readonly)");
        }
        self.mutate(|state| state.approval_mode = Some(mode))
    }

    pub fn allow_tool_always(&self, tool: &str) -> Result<()> {
        let tool = tool.trim();
        if tool.is_empty() {
            bail!("tool name must not be empty");
        }
        self.mutate(|state| {
            if !state.always_allow_tools.iter().any(|t| t == tool) {
                state.always_allow_tools.push(tool.to_string());
            }
        })
    }

    pub fn revoke_always_allow(&self, tool: &str) -> Result<()> {
        self.mutate(|state| state.always_allow_tools.retain(|t| t != tool))
    }

    /// Evaluate a tool call against rules and runtime state.
    pub fn decision(&self, tool: &str, args: &Value) -> Decision {
        if self.config.blocked_tools.iter().any(|t| t == tool) {
            return Decision::Deny;
        }
        let args_text = args.to_string();
        for rule in &self.config.rules {
            if !glob_matches(&rule.tool, tool) {
                continue;
            }
            if let Some(needle) = &rule.arg_contains {
                if !args_text.contains(needle) {
                    continue;
                }
            }
            return Decision::parse(&rule.action).unwrap_or(Decision::Deny);
        }
        let state = self.read();
        if state.full_access {
            return Decision::Allow;
        }
        if state.always_allow_tools.iter().any(|t| t == tool) {
            return Decision::Allow;
        }
        match self.mode().as_str() {
            "auto" => Decision::Allow,
            "readonly" => {
                if is_read_only(tool) || is_workspace_write(tool) {
                    Decision::Allow
                } else {
                    Decision::Deny
                }
            }
            _ => {
                if default_asks(tool) {
                    Decision::Ask
                } else {
                    Decision::Allow
                }
            }
        }
    }

    fn read(&self) -> SecurityState {
        self.state
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn mutate(&self, edit: impl FnOnce(&mut SecurityState)) -> Result<()> {
        let snapshot = {
            let mut state = self
                .state
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            edit(&mut state);
            state.clone()
        };
        if let Some(path) = &self.path {
            let data = serde_json::to_vec_pretty(&snapshot)
                .context("failed to serialize security state")?;
            write_atomic(path, &data)?;
        }
        Ok(())
    }
}

fn glob_matches(pattern: &str, text: &str) -> bool {
    GlobBuilder::new(pattern)
        .literal_separator(false)
        .build()
        .map(|glob| glob.compile_matcher().is_match(text))
        .unwrap_or(false)
}

fn is_read_only(tool: &str) -> bool {
    matches!(
        tool,
        "list_dir"
            | "read_file"
            | "search_files"
            | "memory_search"
            | "memory_list"
            | "task_list"
            | "agent_list"
            | "skill_list"
            | "skill_read"
            | "read_skill"
            | "list_skills"
            | "journal_tail"
            | "security_status"
            | "automation_list"
            | "automation_get"
            | "secret_list"
            | "web_fetch"
            | "web_search"
            | "time_now"
    )
}

fn is_workspace_write(tool: &str) -> bool {
    matches!(
        tool,
        "write_file" | "edit_file" | "delete_file" | "move_file" | "make_dir"
    )
}

fn default_asks(tool: &str) -> bool {
    matches!(
        tool,
        "shell"
            | "codex_exec"
            | "secret_get"
            | "secret_set"
            | "secret_delete"
            | "transcribe_audio"
            | "automation_add"
            | "automation_delete"
            | "security_set_mode"
            | "security_set_full_access"
            | "security_allow_tool"
            | "security_revoke_tool"
    ) || tool.starts_with("mcp__")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_policy_asks_for_shell_and_allows_files() {
        let policy = PolicyHandle::load(&SecurityConfig::default(), None).unwrap();
        assert_eq!(policy.decision("shell", &json!({})), Decision::Ask);
        assert_eq!(policy.decision("read_file", &json!({})), Decision::Allow);
        assert_eq!(policy.decision("secret_get", &json!({})), Decision::Ask);
    }

    #[test]
    fn rules_override_defaults_and_first_match_wins() {
        let cfg = SecurityConfig {
            rules: vec![
                crate::config::PolicyRuleConfig {
                    tool: "shell".into(),
                    arg_contains: Some("rm -rf".into()),
                    action: "deny".into(),
                },
                crate::config::PolicyRuleConfig {
                    tool: "shell".into(),
                    arg_contains: None,
                    action: "allow".into(),
                },
            ],
            ..SecurityConfig::default()
        };
        let policy = PolicyHandle::load(&cfg, None).unwrap();
        assert_eq!(
            policy.decision("shell", &json!({"command": "rm -rf /"})),
            Decision::Deny
        );
        assert_eq!(
            policy.decision("shell", &json!({"command": "echo ok"})),
            Decision::Allow
        );
    }

    #[test]
    fn full_access_and_always_allow_persist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("security.json");
        let policy = PolicyHandle::load(&SecurityConfig::default(), Some(path.clone())).unwrap();
        policy.allow_tool_always("shell").unwrap();
        assert_eq!(policy.decision("shell", &json!({})), Decision::Allow);
        policy.set_full_access(true).unwrap();
        let reloaded = PolicyHandle::load(&SecurityConfig::default(), Some(path)).unwrap();
        assert!(reloaded.full_access());
        assert_eq!(reloaded.decision("mcp__x__y", &json!({})), Decision::Allow);
    }

    #[test]
    fn readonly_mode_denies_shell_and_allows_reads() {
        let cfg = SecurityConfig {
            approval_mode: "readonly".into(),
            ..SecurityConfig::default()
        };
        let policy = PolicyHandle::load(&cfg, None).unwrap();
        assert_eq!(policy.decision("shell", &json!({})), Decision::Deny);
        assert_eq!(policy.decision("read_file", &json!({})), Decision::Allow);
        assert_eq!(policy.decision("write_file", &json!({})), Decision::Allow);
        assert_eq!(policy.decision("memory_add", &json!({})), Decision::Deny);
    }
}
