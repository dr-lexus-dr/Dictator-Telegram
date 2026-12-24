use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryItem {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MemoryFile {
    items: Vec<MemoryItem>,
}

#[derive(Clone)]
pub struct MemoryStore {
    path: PathBuf,
    max_items: usize,
    inner: Arc<Mutex<MemoryFile>>,
}

impl MemoryStore {
    pub fn load(path: PathBuf, max_items: usize) -> Result<Self> {
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read memory file {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse memory file {}", path.display()))?
        } else {
            MemoryFile::default()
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

    fn save(&self, file: &MemoryFile) -> Result<()> {
        let data = serde_json::to_vec_pretty(file).context("failed to serialize memory")?;
        write_atomic(&self.path, &data)
    }

    pub fn add(&self, text: &str, tags: &[String]) -> Result<MemoryItem> {
        let text = text.trim();
        if text.is_empty() {
            bail!("memory text must not be empty");
        }
        if text.chars().count() > 8000 {
            bail!("memory text is too long (maximum 8000 characters)");
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Utc::now().to_rfc3339();
        let item = MemoryItem {
            id: format!("mem_{}", Uuid::new_v4().simple()),
            text: text.to_string(),
            tags: normalize_tags(tags),
            created_at: now.clone(),
            updated_at: now,
        };
        guard.items.push(item.clone());
        if guard.items.len() > self.max_items {
            let excess = guard.items.len() - self.max_items;
            guard.items.drain(0..excess);
        }
        self.save(&guard)?;
        Ok(item)
    }

    pub fn list(&self, limit: usize) -> Vec<MemoryItem> {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .items
            .iter()
            .rev()
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<MemoryItem> {
        let needles: Vec<String> = query
            .split_whitespace()
            .map(|part| part.to_lowercase())
            .filter(|part| !part.is_empty())
            .collect();
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut scored: Vec<(usize, &MemoryItem)> = guard
            .items
            .iter()
            .filter_map(|item| {
                let haystack = format!("{} {}", item.text, item.tags.join(" ")).to_lowercase();
                if needles.is_empty() {
                    return Some((1, item));
                }
                let mut score = 0usize;
                for needle in &needles {
                    if !haystack.contains(needle) {
                        return None;
                    }
                    score += haystack.matches(needle).count();
                }
                Some((score, item))
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.created_at.cmp(&a.1.created_at))
        });
        scored
            .into_iter()
            .take(limit.max(1))
            .map(|(_, item)| item.clone())
            .collect()
    }

    /// Offline hybrid semantic recall combining word-level hits and character
    /// trigram cosine similarity (works across English & Russian morphology
    /// without requiring external embedding APIs).
    pub fn recall_semantic(&self, query: &str, limit: usize) -> Vec<MemoryItem> {
        let exact = self.search(query, limit);
        if exact.len() >= limit.max(1) {
            return exact;
        }
        let q_grams = char_trigrams(&query.to_lowercase());
        if q_grams.is_empty() {
            return exact;
        }
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut seen: std::collections::HashSet<String> =
            exact.iter().map(|i| i.id.clone()).collect();
        let mut ranked: Vec<(f32, MemoryItem)> = guard
            .items
            .iter()
            .filter(|item| !seen.contains(&item.id))
            .filter_map(|item| {
                let text = format!("{} {}", item.text, item.tags.join(" ")).to_lowercase();
                let grams = char_trigrams(&text);
                let sim = cosine_similarity(&q_grams, &grams);
                (sim >= 0.14).then_some((sim, item.clone()))
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out = exact;
        for (_, item) in ranked {
            if out.len() >= limit.max(1) {
                break;
            }
            if seen.insert(item.id.clone()) {
                out.push(item);
            }
        }
        out
    }

    pub fn delete(&self, id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.items.len();
        guard.items.retain(|item| item.id != id);
        let removed = guard.items.len() != before;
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
        let count = guard.items.len();
        guard.items.clear();
        if count > 0 {
            self.save(&guard)?;
        }
        Ok(count)
    }
}

fn char_trigrams(text: &str) -> std::collections::HashMap<String, f32> {
    let clean: Vec<char> = text
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    let mut freq = std::collections::HashMap::new();
    for win in clean.windows(3) {
        let gram: String = win.iter().collect();
        if !gram.trim().is_empty() {
            *freq.entry(gram).or_insert(0.0) += 1.0;
        }
    }
    freq
}

fn cosine_similarity(
    a: &std::collections::HashMap<String, f32>,
    b: &std::collections::HashMap<String, f32>,
) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0_f32;
    let mut norm_a = 0.0_f32;
    let mut norm_b = 0.0_f32;
    for (k, v) in a {
        norm_a += v * v;
        if let Some(bv) = b.get(k) {
            dot += v * bv;
        }
    }
    for v in b.values() {
        norm_b += v * v;
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a.sqrt() * norm_b.sqrt())
    }
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for tag in tags {
        let tag = tag.trim().trim_start_matches('#').to_lowercase();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_persists_searches_and_respects_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memory.json");
        let store = MemoryStore::load(path.clone(), 3).unwrap();
        store
            .add("Любимый редактор — Neovim", &["prefs".into()])
            .unwrap();
        store
            .add("День рождения Ани 5 мая", &["people".into()])
            .unwrap();
        store.add("Сервер 10.0.0.5", &["infra".into()]).unwrap();
        store.add("четвёртая запись", &[]).unwrap();
        assert_eq!(store.list(10).len(), 3);
        let found = store.search("сервер 10.0.0.5 infra", 5);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].tags, vec!["infra"]);
        assert!(store.search("neovim", 5).is_empty());
        let reloaded = MemoryStore::load(path, 3).unwrap();
        assert_eq!(reloaded.list(10).len(), 3);
        assert!(found[0].id.starts_with("mem_"));
    }

    #[test]
    fn semantic_recall_matches_inflected_russian_and_english() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::load(dir.path().join("mem.json"), 20).unwrap();
        store
            .add(
                "Пользователь программирует на Rust и предпочитает Neovim",
                &["dev".into()],
            )
            .unwrap();
        store
            .add("Встреча с командой дизайна по вторникам", &["work".into()])
            .unwrap();
        let hits = store.recall_semantic("программирование rust", 5);
        assert!(!hits.is_empty());
        assert!(hits[0].text.contains("Rust"));
    }
}
