use crate::agents::AgentStore;
use crate::automations::AutomationStore;
use crate::config::Config;
use crate::journal::Journal;
use crate::mcp::McpManager;
use crate::memory::MemoryStore;
use crate::paths;
use crate::secrets::SecretVault;
use crate::security::PolicyHandle;
use crate::skills::SkillStore;
use crate::tasks::TaskStore;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::OnceCell;

/// Shared local services backing an agent: persistent memory, tasks, agent
/// profiles, automations, journal, encrypted secrets, skills and policy state.
#[derive(Clone)]
pub struct Runtime {
    pub config: Config,
    pub data_dir: PathBuf,
    pub workspace_dir: PathBuf,
    pub memory: MemoryStore,
    pub tasks: TaskStore,
    pub agents: AgentStore,
    pub automations: AutomationStore,
    pub journal: Journal,
    pub secrets: SecretVault,
    pub skills: SkillStore,
    pub policy: PolicyHandle,
    mcp: Arc<OnceCell<Arc<McpManager>>>,
}

impl Runtime {
    pub fn load(config: Config) -> Result<Arc<Self>> {
        Self::load_in(config, paths::data_dir())
    }

    pub fn load_in(config: Config, data_dir: impl AsRef<Path>) -> Result<Arc<Self>> {
        let data_dir = data_dir.as_ref().to_path_buf();
        fs::create_dir_all(&data_dir).with_context(|| {
            format!(
                "failed to create Dictator data directory {}",
                data_dir.display()
            )
        })?;
        let workspace_dir = config.tools.resolved_workspace_dir();
        fs::create_dir_all(&workspace_dir).with_context(|| {
            format!(
                "failed to create tool workspace {}",
                workspace_dir.display()
            )
        })?;
        let workspace_dir = fs::canonicalize(&workspace_dir).unwrap_or(workspace_dir);

        let memory = MemoryStore::load(data_dir.join("memory.json"), config.memory.max_items)?;
        let tasks = TaskStore::load(data_dir.join("tasks.json"))?;
        let agents = AgentStore::load(data_dir.join("agents.json"))?;
        let automations = AutomationStore::load(data_dir.join("automations.json"))?;
        let journal = Journal::new(data_dir.join("journal.jsonl"));
        let secrets =
            SecretVault::load(data_dir.join("secrets.key"), data_dir.join("secrets.json"))?;
        let policy = PolicyHandle::load(&config.security, Some(data_dir.join("security.json")))?;

        let skills_dir = data_dir.join("skills");
        if config.skills.enabled {
            fs::create_dir_all(&skills_dir).ok();
        }
        let mut skill_roots: Vec<PathBuf> = config.skills.dirs.clone();
        if config.skills.enabled {
            skill_roots.push(skills_dir);
            skill_roots.push(workspace_dir.join("skills"));
        }
        let skills = SkillStore::new(skill_roots, config.skills.max_skill_bytes);

        Ok(Arc::new(Self {
            config,
            data_dir,
            workspace_dir,
            memory,
            tasks,
            agents,
            automations,
            journal,
            secrets,
            skills,
            policy,
            mcp: Arc::new(OnceCell::new()),
        }))
    }

    /// Lazily initialize configured MCP servers once per runtime.
    pub async fn mcp(&self) -> Arc<McpManager> {
        self.mcp
            .get_or_init(|| async { McpManager::start(&self.config.mcp).await })
            .await
            .clone()
    }

    pub fn memory_enabled(&self) -> bool {
        self.config.tools.enabled && self.config.tools.memory && self.config.memory.enabled
    }

    pub fn tasks_enabled(&self) -> bool {
        self.config.tools.enabled && self.config.tools.tasks && self.config.tasks.enabled
    }

    pub fn agents_enabled(&self) -> bool {
        self.config.tools.enabled && self.config.tools.agents && self.config.agents.enabled
    }

    pub fn skills_enabled(&self) -> bool {
        self.config.tools.enabled && self.config.tools.skills && self.config.skills.enabled
    }

    pub fn automations_enabled(&self) -> bool {
        self.config.automations.enabled
    }
}
