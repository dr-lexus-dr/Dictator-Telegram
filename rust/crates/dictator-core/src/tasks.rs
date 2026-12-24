use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: i64,
    #[serde(default)]
    pub due: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn default_status() -> String {
    "todo".into()
}

fn default_priority() -> i64 {
    3
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct TaskFile {
    tasks: Vec<Task>,
}

#[derive(Debug, Clone, Default)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i64>,
    pub due: Option<Option<String>>,
}

#[derive(Clone)]
pub struct TaskStore {
    path: PathBuf,
    inner: Arc<Mutex<TaskFile>>,
}

impl TaskStore {
    pub fn load(path: PathBuf) -> Result<Self> {
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read tasks file {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse tasks file {}", path.display()))?
        } else {
            TaskFile::default()
        };
        Ok(Self {
            path,
            inner: Arc::new(Mutex::new(file)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn save(&self, file: &TaskFile) -> Result<()> {
        let data = serde_json::to_vec_pretty(file).context("failed to serialize tasks")?;
        write_atomic(&self.path, &data)
    }

    pub fn add(
        &self,
        title: &str,
        notes: &str,
        priority: Option<i64>,
        due: Option<String>,
    ) -> Result<Task> {
        let title = title.trim();
        if title.is_empty() {
            bail!("task title must not be empty");
        }
        let priority = priority.unwrap_or(3);
        if !(1..=5).contains(&priority) {
            bail!("task priority must be between 1 and 5");
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Utc::now().to_rfc3339();
        let task = Task {
            id: format!("task_{}", &Uuid::new_v4().simple().to_string()[..12]),
            title: title.to_string(),
            notes: notes.trim().to_string(),
            status: default_status(),
            priority,
            due: due
                .map(|value| value.trim().to_string())
                .filter(|v| !v.is_empty()),
            created_at: now.clone(),
            updated_at: now,
        };
        guard.tasks.push(task.clone());
        self.save(&guard)?;
        Ok(task)
    }

    pub fn list(&self, status: Option<&str>) -> Vec<Task> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut tasks: Vec<Task> = guard
            .tasks
            .iter()
            .filter(|task| status.map(|s| task.status == s).unwrap_or(true))
            .cloned()
            .collect();
        tasks.sort_by(|a, b| {
            status_rank(&a.status)
                .cmp(&status_rank(&b.status))
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.created_at.cmp(&b.created_at))
        });
        tasks
    }

    pub fn get(&self, id: &str) -> Option<Task> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.tasks.iter().find(|task| task.id == id).cloned()
    }

    pub fn update(&self, id: &str, patch: TaskPatch) -> Result<Task> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let task = guard
            .tasks
            .iter_mut()
            .find(|task| task.id == id)
            .with_context(|| format!("task `{id}` not found"))?;
        if let Some(title) = patch.title {
            let title = title.trim();
            if title.is_empty() {
                bail!("task title must not be empty");
            }
            task.title = title.to_string();
        }
        if let Some(notes) = patch.notes {
            task.notes = notes.trim().to_string();
        }
        if let Some(status) = patch.status {
            let status = normalize_status(&status)?;
            task.status = status;
        }
        if let Some(priority) = patch.priority {
            if !(1..=5).contains(&priority) {
                bail!("task priority must be between 1 and 5");
            }
            task.priority = priority;
        }
        if let Some(due) = patch.due {
            task.due = due.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        }
        task.updated_at = Utc::now().to_rfc3339();
        let updated = task.clone();
        self.save(&guard)?;
        Ok(updated)
    }

    pub fn complete(&self, id: &str) -> Result<Task> {
        self.update(
            id,
            TaskPatch {
                status: Some("done".into()),
                ..TaskPatch::default()
            },
        )
    }

    pub fn delete(&self, id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.tasks.len();
        guard.tasks.retain(|task| task.id != id);
        let removed = guard.tasks.len() != before;
        if removed {
            self.save(&guard)?;
        }
        Ok(removed)
    }
}

fn status_rank(status: &str) -> u8 {
    match status {
        "doing" | "in_progress" => 0,
        "todo" => 1,
        "done" => 2,
        _ => 3,
    }
}

fn normalize_status(status: &str) -> Result<String> {
    let status = status.trim().to_ascii_lowercase();
    let normalized = match status.as_str() {
        "todo" | "open" => "todo",
        "doing" | "in_progress" | "in-progress" => "doing",
        "done" | "completed" | "complete" => "done",
        "blocked" => "blocked",
        _ => bail!("unknown task status '{status}' (expected todo, doing, done or blocked)"),
    };
    Ok(normalized.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_lifecycle_and_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.json");
        let store = TaskStore::load(path.clone()).unwrap();
        let task = store
            .add("Написать тесты", "покрыть API", Some(2), None)
            .unwrap();
        assert_eq!(store.list(Some("todo")).len(), 1);
        let updated = store
            .update(
                &task.id,
                TaskPatch {
                    status: Some("doing".into()),
                    notes: Some("в процессе".into()),
                    ..TaskPatch::default()
                },
            )
            .unwrap();
        assert_eq!(updated.status, "doing");
        store.complete(&task.id).unwrap();
        let reloaded = TaskStore::load(path).unwrap();
        assert_eq!(reloaded.list(Some("done")).len(), 1);
        assert!(reloaded.delete(&task.id).unwrap());
        assert!(reloaded.list(None).is_empty());
    }
}
