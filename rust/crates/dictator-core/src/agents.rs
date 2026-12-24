use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentProfile {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub max_iterations: Option<usize>,
    /// Optional list of allowed tool names; empty means all configured tools.
    #[serde(default)]
    pub tools: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AgentsFile {
    agents: Vec<AgentProfile>,
}

#[derive(Clone)]
pub struct AgentStore {
    path: PathBuf,
    inner: Arc<Mutex<AgentsFile>>,
}

impl AgentStore {
    pub fn load(path: PathBuf) -> Result<Self> {
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read agents file {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse agents file {}", path.display()))?
        } else {
            AgentsFile::default()
        };
        Ok(Self {
            path,
            inner: Arc::new(Mutex::new(file)),
        })
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    fn save(&self, file: &AgentsFile) -> Result<()> {
        let data = serde_json::to_vec_pretty(file).context("failed to serialize agents")?;
        write_atomic(&self.path, &data)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert(
        &self,
        name: &str,
        description: &str,
        system_prompt: &str,
        model: Option<String>,
        provider: Option<String>,
        max_iterations: Option<usize>,
        tools: Vec<String>,
    ) -> Result<AgentProfile> {
        let name = validate_name(name)?;
        if system_prompt.trim().is_empty() {
            bail!("system_prompt must not be empty");
        }
        if let Some(provider) = provider.as_deref() {
            crate::config::Provider::parse(provider)?;
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Utc::now().to_rfc3339();
        let clean_tools: Vec<String> = tools
            .into_iter()
            .map(|tool| tool.trim().to_string())
            .filter(|tool| !tool.is_empty())
            .collect();
        let profile = if let Some(existing) = guard.agents.iter_mut().find(|a| a.name == name) {
            existing.description = description.trim().to_string();
            existing.system_prompt = system_prompt.trim().to_string();
            existing.model = model.filter(|value| !value.trim().is_empty());
            existing.provider = provider;
            existing.max_iterations = max_iterations;
            existing.tools = clean_tools;
            existing.updated_at = now;
            existing.clone()
        } else {
            let profile = AgentProfile {
                name: name.clone(),
                description: description.trim().to_string(),
                system_prompt: system_prompt.trim().to_string(),
                model: model.filter(|value| !value.trim().is_empty()),
                provider,
                max_iterations,
                tools: clean_tools,
                created_at: now.clone(),
                updated_at: now,
            };
            guard.agents.push(profile.clone());
            profile
        };
        self.save(&guard)?;
        Ok(profile)
    }

    pub fn list(&self) -> Vec<AgentProfile> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut agents = guard.agents.clone();
        agents.sort_by(|a, b| a.name.cmp(&b.name));
        agents
    }

    pub fn get(&self, name: &str) -> Option<AgentProfile> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.agents.iter().find(|a| a.name == name).cloned()
    }

    pub fn delete(&self, name: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.agents.len();
        guard.agents.retain(|a| a.name != name);
        let removed = guard.agents.len() != before;
        if removed {
            self.save(&guard)?;
        }
        Ok(removed)
    }
}

pub fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 48 {
        bail!("agent name must be 1..=48 characters");
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("agent name may only contain letters, digits, '-' and '_'");
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_upsert_list_and_delete() {
        let dir = tempfile::tempdir().unwrap();
        let store = AgentStore::load(dir.path().join("agents.json")).unwrap();
        store
            .upsert(
                "researcher",
                "Ищет факты",
                "Ты исследователь.",
                Some("gpt-4o-mini".into()),
                None,
                Some(5),
                vec!["web_search".into()],
            )
            .unwrap();
        store
            .upsert(
                "researcher",
                "Обновлено",
                "Ты лучший исследователь.",
                None,
                None,
                None,
                vec![],
            )
            .unwrap();
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.get("researcher").unwrap().description, "Обновлено");
        assert!(store
            .upsert("bad name!", "", "x", None, None, None, vec![])
            .is_err());
        assert!(store.delete("researcher").unwrap());
        assert!(store.get("researcher").is_none());
    }
}
