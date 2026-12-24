use anyhow::{Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub ts: String,
    /// Event type, e.g. `tool`, `automation`, `approval`.
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl JournalEntry {
    pub fn new(event: &str) -> Self {
        Self {
            ts: Utc::now().to_rfc3339(),
            event: event.to_string(),
            session: None,
            actor: None,
            tool: None,
            decision: None,
            details: None,
        }
    }

    pub fn session(mut self, value: impl Into<String>) -> Self {
        self.session = Some(value.into());
        self
    }

    pub fn actor(mut self, value: impl Into<String>) -> Self {
        self.actor = Some(value.into());
        self
    }

    pub fn tool(mut self, value: impl Into<String>) -> Self {
        self.tool = Some(value.into());
        self
    }

    pub fn decision(mut self, value: impl Into<String>) -> Self {
        self.decision = Some(value.into());
        self
    }

    pub fn details(mut self, value: Value) -> Self {
        self.details = Some(value);
        self
    }
}

/// Append-only JSON Lines audit journal.
#[derive(Clone)]
pub struct Journal {
    path: PathBuf,
    lock: Arc<Mutex<()>>,
}

impl Journal {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, entry: &JournalEntry) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create journal directory {}", parent.display())
                })?;
            }
        }
        let line = serde_json::to_string(entry).context("failed to serialize journal entry")?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .with_context(|| format!("failed to open journal {}", self.path.display()))?;
        writeln!(file, "{line}")
            .with_context(|| format!("failed to append to journal {}", self.path.display()))?;
        Ok(())
    }

    pub fn tail(&self, limit: usize) -> Result<Vec<JournalEntry>> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.path)
            .with_context(|| format!("failed to read journal {}", self.path.display()))?;
        let mut entries: Vec<JournalEntry> = raw
            .lines()
            .rev()
            .take(limit.max(1))
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        entries.reverse();
        Ok(entries)
    }

    pub fn clear(&self) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.path.exists() {
            fs::write(&self.path, b"")
                .with_context(|| format!("failed to clear journal {}", self.path.display()))?;
        }
        Ok(())
    }

    pub fn export_pretty(&self, limit: usize) -> Result<String> {
        let entries = self.tail(limit)?;
        serde_json::to_string_pretty(&entries).context("failed to format journal export")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_appends_and_tails() {
        let dir = tempfile::tempdir().unwrap();
        let journal = Journal::new(dir.path().join("nested").join("journal.jsonl"));
        for index in 0..3 {
            journal
                .append(
                    &JournalEntry::new("tool")
                        .tool("shell")
                        .decision(format!("allow-{index}")),
                )
                .unwrap();
        }
        let tail = journal.tail(2).unwrap();
        assert_eq!(tail.len(), 2);
        assert_eq!(tail[0].decision.as_deref(), Some("allow-1"));
        assert_eq!(tail[1].decision.as_deref(), Some("allow-2"));
    }
}
