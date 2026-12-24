use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Dimensionality of Dictator's built-in offline local dense vector embeddings.
pub const LOCAL_EMBEDDING_DIM: usize = 256;

/// Persistent local vector index stored alongside `memory.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorIndexFile {
    pub dim: usize,
    pub model: String,
    #[serde(default)]
    pub vectors: BTreeMap<String, Vec<f32>>,
}

impl Default for VectorIndexFile {
    fn default() -> Self {
        Self {
            dim: LOCAL_EMBEDDING_DIM,
            model: "dictator-local-subword-256".to_string(),
            vectors: BTreeMap::new(),
        }
    }
}

/// Computes a deterministic, L2-normalized 256-dimensional local semantic embedding
/// using signed feature hashing over stemmed Unicode words, word bigrams, character
/// 3/4-grams (for cross-form English & Russian morphology), and boosted tags.
///
/// Works 100% offline with zero external API keys or multi-hundred-MB downloads.
pub fn embed_local(text: &str, tags: &[String]) -> Vec<f32> {
    let mut vec = vec![0.0_f32; LOCAL_EMBEDDING_DIM];
    let lowered = text.to_lowercase();

    let tokens = tokenize_words(&lowered);
    let stemmed: Vec<String> = tokens.iter().map(|t| light_stem(t)).collect();

    // 1. Stemmed word unigrams (strong semantic anchor)
    for stem in &stemmed {
        accumulate_feature(&mut vec, "w", stem, 2.2);
    }

    // 2. Word bigrams (multi-word concept phrases)
    for pair in stemmed.windows(2) {
        let bigram = format!("{}_{}", pair[0], pair[1]);
        accumulate_feature(&mut vec, "b", &bigram, 1.6);
    }

    // 3. Subword character 3-grams and 4-grams (handles inflections, prefixes, typos)
    for token in &tokens {
        let padded = format!("<{token}>");
        let chars: Vec<char> = padded.chars().collect();
        for win in chars.windows(3) {
            let gram: String = win.iter().collect();
            accumulate_feature(&mut vec, "c3", &gram, 0.85);
        }
        for win in chars.windows(4) {
            let gram: String = win.iter().collect();
            accumulate_feature(&mut vec, "c4", &gram, 1.0);
        }
    }

    // 4. Tag boost
    for tag in tags {
        let clean = tag.trim().trim_start_matches('#').to_lowercase();
        if !clean.is_empty() {
            accumulate_feature(&mut vec, "tag", &clean, 2.5);
            accumulate_feature(&mut vec, "w", &light_stem(&clean), 1.4);
        }
    }

    l2_normalize(&mut vec);
    vec
}

/// Optional neural dense embedding via any OpenAI-compatible `/embeddings` endpoint
/// (OpenAI `text-embedding-3-small`, Ollama `nomic-embed-text`, etc.).
pub async fn fetch_remote_embedding(
    base_url: &str,
    api_key: Option<&str>,
    model: &str,
    input: &str,
) -> Result<Vec<f32>> {
    let url = format!("{}/embeddings", base_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .context("failed to build embedding HTTP client")?;
    let mut req = client.post(&url).json(&serde_json::json!({
        "model": model,
        "input": input,
    }));
    if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
        req = req.bearer_auth(key);
    }
    let resp = req
        .send()
        .await
        .with_context(|| format!("embeddings request to {url} failed"))?;
    if !resp.status().is_success() {
        return Err(anyhow!("embeddings API returned HTTP {}", resp.status()));
    }
    let json: serde_json::Value = resp
        .json()
        .await
        .context("invalid JSON from embeddings API")?;
    let mut vec: Vec<f32> = json
        .pointer("/data/0/embedding")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| anyhow!("embeddings response missing data[0].embedding"))?
        .iter()
        .filter_map(|v| v.as_f64().map(|f| f as f32))
        .collect();
    if vec.is_empty() {
        return Err(anyhow!("empty embedding vector returned"));
    }
    l2_normalize(&mut vec);
    Ok(vec)
}

/// Cosine similarity for two L2-normalized dense vectors (or arbitrary vectors).
pub fn dot_cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0_f32;
    let mut na = 0.0_f32;
    let mut nb = 0.0_f32;
    for (&x, &y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na <= 1e-12 || nb <= 1e-12 {
        0.0
    } else {
        (dot / (na.sqrt() * nb.sqrt())).clamp(-1.0, 1.0)
    }
}

pub fn tokenize_words(lowered: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in lowered.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            current.push(ch);
        } else if !current.is_empty() {
            let trimmed = current.trim_matches(['.', '-', '_']);
            if trimmed.chars().count() >= 2 {
                tokens.push(trimmed.to_string());
            }
            current.clear();
        }
    }
    if !current.is_empty() {
        let trimmed = current.trim_matches(['.', '-', '_']);
        if trimmed.chars().count() >= 2 {
            tokens.push(trimmed.to_string());
        }
    }
    tokens
}

/// Lightweight bilingual (English + Russian) inflection stemmer so inflected
/// queries match stored memories cleanly without heavy external dictionary tables.
pub fn light_stem(word: &str) -> String {
    let char_len = word.chars().count();
    if char_len <= 4 {
        return word.to_string();
    }

    // Russian common noun/verb/adjective endings (longest first)
    const RU_SUFFIXES: &[&str] = &[
        "ование",
        "евание",
        "ировать",
        "оваться",
        "иваться",
        "аться",
        "яться",
        "овать",
        "евать",
        "ения",
        "ение",
        "ания",
        "ание",
        "ами",
        "ями",
        "ого",
        "его",
        "ому",
        "ему",
        "ыми",
        "ими",
        "уют",
        "ают",
        "яют",
        "ует",
        "ает",
        "яет",
        "ить",
        "ать",
        "ять",
        "еть",
        "ов",
        "ев",
        "ей",
        "ам",
        "ям",
        "ах",
        "ях",
        "ом",
        "ем",
        "ой",
        "ий",
        "ый",
        "ая",
        "яя",
        "ое",
        "ее",
        "ые",
        "ие",
        "ую",
        "юю",
        "а",
        "я",
        "у",
        "ю",
        "ы",
        "и",
        "е",
        "о",
    ];
    for suf in RU_SUFFIXES {
        if let Some(stem) = word.strip_suffix(suf) {
            if stem.chars().count() >= 4 {
                return stem.to_string();
            }
        }
    }

    // English common suffixes (longest first)
    const EN_SUFFIXES: &[&str] = &[
        "ation", "ment", "ness", "able", "ible", "ing", "ies", "ied", "ers", "ed", "es", "ly", "s",
    ];
    for suf in EN_SUFFIXES {
        if let Some(stem) = word.strip_suffix(suf) {
            if stem.chars().count() >= 3 {
                return stem.to_string();
            }
        }
    }

    word.to_string()
}

fn accumulate_feature(vec: &mut [f32], namespace: &str, feature: &str, weight: f32) {
    let mut hasher = Sha256::new();
    hasher.update(namespace.as_bytes());
    hasher.update(b":");
    hasher.update(feature.as_bytes());
    let digest = hasher.finalize();

    // Two independent signed projections reduce hash collisions dramatically
    let idx1 = u16::from_le_bytes([digest[0], digest[1]]) as usize % vec.len();
    let sign1 = if digest[2] & 1 == 0 { 1.0 } else { -1.0 };
    vec[idx1] += sign1 * weight;

    let idx2 = u16::from_le_bytes([digest[3], digest[4]]) as usize % vec.len();
    let sign2 = if digest[5] & 1 == 0 { 1.0 } else { -1.0 };
    vec[idx2] += sign2 * weight * 0.7;
}

fn l2_normalize(vec: &mut [f32]) {
    let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_embeddings_score_semantically_related_en_and_ru_higher() {
        let v_rust = embed_local(
            "Пользователь программирует на Rust и использует Neovim для кода",
            &["dev".to_string()],
        );
        let v_design = embed_local(
            "Встреча с командой дизайна по вторникам в 11:00",
            &["work".to_string()],
        );
        let q_ru = embed_local("программирование на rust и редактор neovim", &[]);
        assert!(dot_cosine(&q_ru, &v_rust) > dot_cosine(&q_ru, &v_design) + 0.25);

        let v_deploy = embed_local(
            "Deploying Docker containers to Ubuntu server",
            &["infra".into()],
        );
        let q_en = embed_local("how we deployed ubuntu docker servers", &[]);
        assert!(dot_cosine(&q_en, &v_deploy) > dot_cosine(&q_en, &v_design) + 0.20);
    }

    #[test]
    fn embeddings_are_unit_normalized() {
        let v = embed_local("Dictator Pocket Jarvis local vector store", &["ai".into()]);
        assert_eq!(v.len(), LOCAL_EMBEDDING_DIM);
        let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4);
    }
}
