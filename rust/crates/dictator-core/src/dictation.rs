use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DictationEntry {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub raw_text: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct DictationHistoryFile {
    entries: Vec<DictationEntry>,
}

/// Persistent history of voice dictations (mirrors Dictator's DictationHistory).
#[derive(Clone)]
pub struct DictationHistoryStore {
    path: PathBuf,
    max_items: usize,
    inner: Arc<Mutex<DictationHistoryFile>>,
}

impl DictationHistoryStore {
    pub fn load(path: PathBuf, max_items: usize) -> Result<Self> {
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read dictation history {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse dictation history {}", path.display()))?
        } else {
            DictationHistoryFile::default()
        };
        Ok(Self {
            path,
            max_items: max_items.max(1),
            inner: Arc::new(Mutex::new(file)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn save(&self, file: &DictationHistoryFile) -> Result<()> {
        let data =
            serde_json::to_vec_pretty(file).context("failed to serialize dictation history")?;
        write_atomic(&self.path, &data)
    }

    pub fn add(
        &self,
        text: &str,
        raw_text: Option<String>,
        duration_ms: u64,
        language: Option<String>,
    ) -> Result<DictationEntry> {
        let text = text.trim();
        if text.is_empty() {
            bail!("dictation transcript must not be empty");
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let entry = DictationEntry {
            id: format!("dict_{}", &Uuid::new_v4().simple().to_string()[..12]),
            text: text.to_string(),
            raw_text,
            created_at: Utc::now().to_rfc3339(),
            duration_ms,
            language,
        };
        guard.entries.push(entry.clone());
        if guard.entries.len() > self.max_items {
            let excess = guard.entries.len() - self.max_items;
            guard.entries.drain(0..excess);
        }
        self.save(&guard)?;
        Ok(entry)
    }

    pub fn list(&self) -> Vec<DictationEntry> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.entries.iter().rev().cloned().collect()
    }

    pub fn delete(&self, id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.entries.len();
        guard.entries.retain(|e| e.id != id);
        let removed = guard.entries.len() != before;
        if removed {
            self.save(&guard)?;
        }
        Ok(removed)
    }

    pub fn clear(&self) -> Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count = guard.entries.len();
        guard.entries.clear();
        if count > 0 {
            self.save(&guard)?;
        }
        Ok(count)
    }
}

/// Builds a cleanup prompt for post-processing raw speech-to-text transcripts
/// while preserving numbers and custom vocabulary terms (matching Dictator's
/// cleanup rules).
pub fn build_cleanup_prompt(raw: &str, vocabulary: &str) -> String {
    let vocab_lines: Vec<&str> = vocabulary
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let vocab_block = if vocab_lines.is_empty() {
        String::new()
    } else {
        format!(
            "\nPreferred spellings / custom vocabulary (use exact casing when applicable):\n- {}\n",
            vocab_lines.join("\n- ")
        )
    };
    format!(
        "Clean up the following dictated speech transcript. Fix punctuation, capitalization, \
         and obvious filler words while keeping the exact meaning, language, and all numbers intact. \
         Return ONLY the cleaned text with no explanations or quotes.{vocab_block}\nTranscript:\n{raw}"
    )
}

/// Guardrail from original Dictator: if both raw and cleaned transcripts contain
/// decimal digit sequences and the digit sequences changed or reordered, keep
/// the original transcript so numbers are never corrupted.
pub fn preserve_digits_guard(raw: &str, cleaned: &str) -> String {
    let raw_digits = extract_digit_groups(raw);
    let cleaned_digits = extract_digit_groups(cleaned);
    if !raw_digits.is_empty() && !cleaned_digits.is_empty() && raw_digits != cleaned_digits {
        raw.trim().to_string()
    } else {
        cleaned.trim().to_string()
    }
}

fn extract_digit_groups(text: &str) -> Vec<String> {
    let mut groups = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            groups.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_persists_and_enforces_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dictation-history.json");
        let store = DictationHistoryStore::load(path.clone(), 2).unwrap();
        let e1 = store
            .add("First note", None, 1200, Some("en".into()))
            .unwrap();
        let e2 = store
            .add("Second note", None, 900, Some("en".into()))
            .unwrap();
        let e3 = store
            .add("Third note", None, 1500, Some("ru".into()))
            .unwrap();
        let items = store.list();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, e3.id);
        assert_eq!(items[1].id, e2.id);
        assert!(!store.delete(&e1.id).unwrap());
        assert!(store.delete(&e2.id).unwrap());
        let reloaded = DictationHistoryStore::load(path, 2).unwrap();
        assert_eq!(reloaded.list().len(), 1);
    }

    #[test]
    fn digit_guard_protects_numbers() {
        assert_eq!(
            preserve_digits_guard(
                "Send 1500 dollars to room 42",
                "Send 1500 dollars to room 42."
            ),
            "Send 1500 dollars to room 42."
        );
        assert_eq!(
            preserve_digits_guard(
                "Send 1500 dollars to room 42",
                "Send 150 dollars to room 42."
            ),
            "Send 1500 dollars to room 42"
        );
    }
}
