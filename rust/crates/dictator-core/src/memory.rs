use crate::embeddings::{
    dot_cosine, embed_local, light_stem, tokenize_words, VectorIndexFile, LOCAL_EMBEDDING_DIM,
};
use crate::paths::write_atomic;
use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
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

/// Ranked Deep Memory hit combining local vector similarity & lexical relevance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryHit {
    pub item: MemoryItem,
    /// Normalized combined relevance score (`0.0..=1.0`).
    pub score: f32,
    /// Raw cosine similarity from the 256-dim local vector index (`-1.0..=1.0`).
    pub vector_similarity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct MemoryFile {
    items: Vec<MemoryItem>,
}

struct MemoryState {
    file: MemoryFile,
    vectors: VectorIndexFile,
}

#[derive(Clone)]
pub struct MemoryStore {
    path: PathBuf,
    vector_path: PathBuf,
    max_items: usize,
    inner: Arc<Mutex<MemoryState>>,
}

impl MemoryStore {
    pub fn load(path: PathBuf, max_items: usize) -> Result<Self> {
        let vector_path = derive_vector_path(&path);
        let file = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read memory file {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse memory file {}", path.display()))?
        } else {
            MemoryFile::default()
        };

        let mut vectors = if vector_path.exists() {
            fs::read(&vector_path)
                .ok()
                .and_then(|raw| serde_json::from_slice::<VectorIndexFile>(&raw).ok())
                .filter(|v| v.dim > 0)
                .unwrap_or_default()
        } else {
            VectorIndexFile::default()
        };

        // Ensure every persisted memory item has an up-to-date vector in the local index
        let mut dirty = false;
        let valid_ids: HashSet<&str> = file.items.iter().map(|i| i.id.as_str()).collect();
        let before = vectors.vectors.len();
        vectors
            .vectors
            .retain(|k, _| valid_ids.contains(k.as_str()));
        if vectors.vectors.len() != before {
            dirty = true;
        }
        if vectors.dim == LOCAL_EMBEDDING_DIM {
            for item in &file.items {
                if !vectors.vectors.contains_key(&item.id) {
                    vectors
                        .vectors
                        .insert(item.id.clone(), embed_local(&item.text, &item.tags));
                    dirty = true;
                }
            }
        }

        let store = Self {
            path,
            vector_path,
            max_items: max_items.max(1),
            inner: Arc::new(Mutex::new(MemoryState { file, vectors })),
        };
        if dirty && !store.list(1).is_empty() {
            let guard = store
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let _ = store.save_vectors(&guard.vectors);
        }
        Ok(store)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn vector_index_path(&self) -> &Path {
        &self.vector_path
    }

    /// Returns `(indexed_vectors, total_items, embedding_dim)` for diagnostics & GUI.
    pub fn vector_stats(&self) -> (usize, usize, usize) {
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            guard.vectors.vectors.len(),
            guard.file.items.len(),
            guard.vectors.dim,
        )
    }

    /// Recomputes all local dense vector embeddings from scratch and persists them.
    pub fn rebuild_vector_index(&self) -> Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut fresh = VectorIndexFile::default();
        for item in &guard.file.items {
            fresh
                .vectors
                .insert(item.id.clone(), embed_local(&item.text, &item.tags));
        }
        let count = fresh.vectors.len();
        guard.vectors = fresh;
        self.save_vectors(&guard.vectors)?;
        Ok(count)
    }

    fn save(&self, state: &MemoryState) -> Result<()> {
        let data = serde_json::to_vec_pretty(&state.file).context("failed to serialize memory")?;
        write_atomic(&self.path, &data)?;
        let _ = self.save_vectors(&state.vectors);
        Ok(())
    }

    fn save_vectors(&self, vectors: &VectorIndexFile) -> Result<()> {
        let data =
            serde_json::to_vec(vectors).context("failed to serialize memory vector index")?;
        write_atomic(&self.vector_path, &data)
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
        let emb = embed_local(&item.text, &item.tags);
        guard.vectors.vectors.insert(item.id.clone(), emb);
        guard.file.items.push(item.clone());
        if guard.file.items.len() > self.max_items {
            let excess = guard.file.items.len() - self.max_items;
            let evicted: Vec<String> = guard.file.items.drain(0..excess).map(|m| m.id).collect();
            for id in evicted {
                guard.vectors.vectors.remove(&id);
            }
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
            .file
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
            .file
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

    /// Stores an external (e.g. OpenAI / Ollama neural) embedding vector for `id`.
    /// If the dimensionality changes from the current index, the index metadata is updated.
    pub fn set_vector(&self, id: &str, model: &str, vector: Vec<f32>) -> Result<()> {
        if vector.is_empty() {
            bail!("embedding vector must not be empty");
        }
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !guard.file.items.iter().any(|i| i.id == id) {
            bail!("memory `{id}` not found");
        }
        if guard.vectors.dim != vector.len() {
            guard.vectors.dim = vector.len();
            guard.vectors.vectors.clear();
        }
        guard.vectors.model = model.to_string();
        guard.vectors.vectors.insert(id.to_string(), vector);
        self.save_vectors(&guard.vectors)?;
        Ok(())
    }

    /// Computes and stores a neural embedding for an existing memory item via an
    /// OpenAI-compatible `/embeddings` endpoint (OpenAI, Ollama, etc.).
    pub async fn index_remote_embedding(
        &self,
        id: &str,
        base_url: &str,
        api_key: Option<&str>,
        model: &str,
    ) -> Result<usize> {
        let input = {
            let guard = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let item = guard
                .file
                .items
                .iter()
                .find(|i| i.id == id)
                .ok_or_else(|| anyhow::anyhow!("memory `{id}` not found"))?;
            if item.tags.is_empty() {
                item.text.clone()
            } else {
                format!("{} [{}]", item.text, item.tags.join(", "))
            }
        };
        let vec =
            crate::embeddings::fetch_remote_embedding(base_url, api_key, model, &input).await?;
        let dim = vec.len();
        self.set_vector(id, model, vec)?;
        Ok(dim)
    }

    /// Deep Memory semantic recall using **Hybrid Reciprocal Rank Fusion (RRF)**:
    /// fuses dense vector cosine similarity with stemmed lexical BM25-style
    /// overlap and returns ranked [`MemoryHit`] results with relevance scores.
    pub fn deep_recall(&self, query: &str, limit: usize) -> Vec<MemoryHit> {
        self.deep_recall_with_vector(query, None, limit)
    }

    /// Hybrid RRF recall that automatically queries the configured remote neural
    /// embedding endpoint (`[memory].embedding_model`) when enabled, falling back
    /// transparently to built-in offline 256-dim vectors when unavailable.
    pub async fn deep_recall_auto(
        &self,
        config: &crate::config::Config,
        query: &str,
        limit: usize,
    ) -> Vec<MemoryHit> {
        if let Some(model) = config
            .memory
            .embedding_model
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
        {
            let base = config
                .memory
                .embedding_base_url
                .as_deref()
                .map(str::trim)
                .filter(|u| !u.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| config.resolved_base_url());
            let key = config.resolved_api_key();
            if let Ok(q_vec) =
                crate::embeddings::fetch_remote_embedding(&base, key.as_deref(), model, query).await
            {
                return self.deep_recall_with_vector(query, Some(&q_vec), limit);
            }
        }
        self.deep_recall(query, limit)
    }

    /// Deep Memory semantic recall allowing a pre-computed neural query vector.
    pub fn deep_recall_with_vector(
        &self,
        query: &str,
        query_vector: Option<&[f32]>,
        limit: usize,
    ) -> Vec<MemoryHit> {
        let q = query.trim();
        let limit = limit.max(1);
        if q.is_empty() {
            return self
                .list(limit)
                .into_iter()
                .map(|item| MemoryHit {
                    item,
                    score: 1.0,
                    vector_similarity: 1.0,
                })
                .collect();
        }

        let local_q_vec = embed_local(q, &[]);
        let q_lower = q.to_lowercase();
        let q_stems: Vec<String> = tokenize_words(&q_lower)
            .into_iter()
            .map(|w| light_stem(&w))
            .collect();

        let guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.file.items.is_empty() {
            return Vec::new();
        }

        // 1. Score all items by dense vector cosine similarity AND lexical stem overlap
        let mut vec_ranks: Vec<(usize, f32)> = Vec::with_capacity(guard.file.items.len());
        let mut lex_ranks: Vec<(usize, f32)> = Vec::with_capacity(guard.file.items.len());

        for (idx, item) in guard.file.items.iter().enumerate() {
            let sim = match (query_vector, guard.vectors.vectors.get(&item.id)) {
                (Some(qv), Some(iv)) if qv.len() == iv.len() => dot_cosine(qv, iv),
                (_, Some(iv)) if local_q_vec.len() == iv.len() => dot_cosine(&local_q_vec, iv),
                _ => {
                    let v = embed_local(&item.text, &item.tags);
                    dot_cosine(&local_q_vec, &v)
                }
            };
            vec_ranks.push((idx, sim));

            let hay = format!("{} {}", item.text, item.tags.join(" ")).to_lowercase();
            let item_stems: HashSet<String> = tokenize_words(&hay)
                .into_iter()
                .map(|w| light_stem(&w))
                .collect();
            let mut lex = 0.0_f32;
            for qs in &q_stems {
                if item_stems.contains(qs) || hay.contains(qs.as_str()) {
                    lex += 1.0;
                }
            }
            if !q_stems.is_empty() {
                lex /= q_stems.len() as f32;
            }
            if hay.contains(&q_lower) {
                lex += 0.5;
            }
            if lex > 0.0 {
                lex_ranks.push((idx, lex));
            }
        }

        vec_ranks.sort_by(|a, b| b.1.total_cmp(&a.1));
        lex_ranks.sort_by(|a, b| b.1.total_cmp(&a.1));

        // 2. Reciprocal Rank Fusion (k = 40) + cosine gating
        let k = 40.0_f32;
        let mut rrf: HashMap<usize, (f32, f32, f32)> = HashMap::new(); // (rrf_sum, vec_sim, lex)
        for (rank, (idx, sim)) in vec_ranks.iter().enumerate() {
            if *sim >= 0.14 {
                let entry = rrf.entry(*idx).or_insert((0.0, *sim, 0.0));
                entry.0 += 1.0 / (k + rank as f32 + 1.0);
                entry.1 = *sim;
            }
        }
        for (rank, (idx, lex)) in lex_ranks.iter().enumerate() {
            let entry = rrf.entry(*idx).or_insert((0.0, 0.0, *lex));
            entry.0 += 1.25 / (k + rank as f32 + 1.0);
            entry.2 = *lex;
        }

        let max_rrf = rrf
            .values()
            .map(|(s, _, _)| *s)
            .fold(0.0_f32, f32::max)
            .max(1e-6);

        let mut ranked: Vec<MemoryHit> = rrf
            .into_iter()
            .map(|(idx, (rrf_score, vec_sim, lex))| {
                let item = guard.file.items[idx].clone();
                // Blend normalized RRF with actual cosine/lexical strength so score reflects confidence
                let raw_conf = (vec_sim.max(0.0) * 0.65 + lex.min(1.0) * 0.35).clamp(0.0, 1.0);
                let norm_rrf = (rrf_score / max_rrf).clamp(0.0, 1.0);
                let score = (norm_rrf * 0.5 + raw_conf * 0.5).clamp(0.0, 1.0);
                MemoryHit {
                    item,
                    score,
                    vector_similarity: vec_sim,
                }
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.vector_similarity.total_cmp(&a.vector_similarity))
                .then_with(|| b.item.created_at.cmp(&a.item.created_at))
        });
        ranked.truncate(limit);
        ranked
    }

    /// Backwards-compatible wrapper returning matched [`MemoryItem`]s from Deep Memory recall.
    pub fn recall_semantic(&self, query: &str, limit: usize) -> Vec<MemoryItem> {
        self.deep_recall(query, limit)
            .into_iter()
            .map(|h| h.item)
            .collect()
    }

    pub fn delete(&self, id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = guard.file.items.len();
        guard.file.items.retain(|item| item.id != id);
        let removed = guard.file.items.len() != before;
        if removed {
            guard.vectors.vectors.remove(id);
            self.save(&guard)?;
        }
        Ok(removed)
    }

    pub fn clear(&self) -> Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let count = guard.file.items.len();
        guard.file.items.clear();
        guard.vectors.vectors.clear();
        if count > 0 {
            self.save(&guard)?;
        }
        Ok(count)
    }
}

fn derive_vector_path(memory_path: &Path) -> PathBuf {
    let stem = memory_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("memory");
    memory_path.with_file_name(format!("{stem}.vectors.json"))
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
        assert_eq!(reloaded.vector_stats(), (3, 3, LOCAL_EMBEDDING_DIM));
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
        let hits = store.deep_recall("программирование rust", 5);
        assert!(!hits.is_empty());
        assert!(hits[0].item.text.contains("Rust"));
        assert!(hits[0].vector_similarity > 0.25);
        assert!(hits[0].score > 0.4);
    }

    #[test]
    fn rebuild_vector_index_persists_vectors() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memory.json");
        let store = MemoryStore::load(path, 10).unwrap();
        store
            .add("Deploy backend with Docker", &["ops".into()])
            .unwrap();
        let count = store.rebuild_vector_index().unwrap();
        assert_eq!(count, 1);
        assert!(store.vector_index_path().exists());
    }

    #[test]
    fn custom_neural_vectors_drive_semantic_recall() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memory.json");
        let store = MemoryStore::load(path.clone(), 10).unwrap();
        let a = store.add("Автомобиль стоит в гараже", &[]).unwrap();
        let b = store.add("Рецепт пасты карбонара", &[]).unwrap();
        store
            .set_vector(&a.id, "text-embedding-3-small", vec![1.0, 0.0, 0.0, 0.0])
            .unwrap();
        store
            .set_vector(&b.id, "text-embedding-3-small", vec![0.0, 1.0, 0.0, 0.0])
            .unwrap();
        // Query using a synonym with zero lexical overlap ("машина") via neural vector
        let hits = store.deep_recall_with_vector("машина", Some(&[0.98, 0.1, 0.0, 0.0]), 2);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].item.id, a.id);
        assert!(hits[0].vector_similarity > 0.9);

        // Reload preserves non-256 neural index dimension
        let reloaded = MemoryStore::load(path, 10).unwrap();
        assert_eq!(reloaded.vector_stats(), (2, 2, 4));
    }
}
