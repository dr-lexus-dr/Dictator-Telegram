use crate::llm::Message;
use crate::paths::write_atomic;
use anyhow::{Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    #[serde(default)]
    pub messages: Vec<Message>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl Session {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            messages: Vec::new(),
            updated_at: None,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SessionFile {
    #[serde(default)]
    sessions: BTreeMap<String, Session>,
}

#[derive(Debug)]
pub struct SessionStore {
    path: PathBuf,
    sessions: BTreeMap<String, Session>,
}

impl SessionStore {
    pub fn load(path: PathBuf) -> Result<Self> {
        if !path.exists() {
            return Ok(Self {
                path,
                sessions: BTreeMap::new(),
            });
        }
        let raw = fs::read(&path)
            .with_context(|| format!("failed to read sessions {}", path.display()))?;
        let file: SessionFile = serde_json::from_slice(&raw)
            .with_context(|| format!("failed to parse sessions {}", path.display()))?;
        Ok(Self {
            path,
            sessions: file.sessions,
        })
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn get(&self, id: &str) -> Option<&Session> {
        self.sessions.get(id)
    }

    pub fn list(&self) -> Vec<Session> {
        let mut sessions: Vec<Session> = self.sessions.values().cloned().collect();
        sessions.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        sessions
    }

    pub fn session_mut(&mut self, id: &str) -> &mut Session {
        self.sessions
            .entry(id.to_string())
            .or_insert_with(|| Session::new(id))
    }

    pub fn reset_session(&mut self, id: &str) -> Result<()> {
        let session = self.session_mut(id);
        session.messages.clear();
        session.updated_at = Some(Utc::now().to_rfc3339());
        self.save()
    }

    pub fn message_count(&self, id: &str) -> usize {
        self.sessions.get(id).map(|s| s.messages.len()).unwrap_or(0)
    }

    pub fn save(&self) -> Result<()> {
        let file = SessionFile {
            sessions: self.sessions.clone(),
        };
        let data = serde_json::to_vec_pretty(&file).context("failed to serialize sessions")?;
        write_atomic(&self.path, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::ToolCall;
    use serde_json::json;

    #[test]
    fn roundtrip_and_reset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        let mut store = SessionStore::load(path.clone()).unwrap();
        {
            let s = store.session_mut("tg:1");
            s.messages.push(Message::User {
                content: "hi".into(),
            });
            s.messages.push(Message::Assistant {
                content: None,
                tool_calls: vec![ToolCall {
                    id: "c1".into(),
                    name: "list_dir".into(),
                    arguments: json!({"path": "."}),
                }],
            });
            s.messages.push(Message::Tool {
                tool_call_id: "c1".into(),
                name: "list_dir".into(),
                content: "(empty directory)".into(),
            });
        }
        store.save().unwrap();

        let mut loaded = SessionStore::load(path).unwrap();
        assert_eq!(loaded.message_count("tg:1"), 3);
        loaded.reset_session("tg:1").unwrap();
        assert_eq!(loaded.message_count("tg:1"), 0);
        let reloaded = SessionStore::load(loaded.path().to_path_buf()).unwrap();
        assert_eq!(reloaded.message_count("tg:1"), 0);
    }
}
