use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct SkillStore {
    roots: Vec<PathBuf>,
    max_bytes: usize,
}

impl SkillStore {
    pub fn new(roots: Vec<PathBuf>, max_bytes: usize) -> Self {
        Self {
            roots,
            max_bytes: max_bytes.max(1024),
        }
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    pub fn list(&self) -> Vec<Skill> {
        let mut skills = Vec::new();
        let mut seen = Vec::new();
        for root in &self.roots {
            let Ok(entries) = fs::read_dir(root) else {
                continue;
            };
            let mut children: Vec<_> = entries.flatten().collect();
            children.sort_by_key(|entry| entry.file_name());
            for entry in children {
                let path = entry.path();
                let file_name = entry.file_name().to_string_lossy().into_owned();
                let (name, file) = if path.is_dir() {
                    let skill_file = path.join("SKILL.md");
                    if !skill_file.is_file() {
                        continue;
                    }
                    (file_name, skill_file)
                } else if path.is_file() {
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if path.extension().and_then(|e| e.to_str()) != Some("md") {
                        continue;
                    }
                    (stem.to_string(), path.clone())
                } else {
                    continue;
                };
                if !valid_skill_name(&name) || seen.contains(&name) {
                    continue;
                }
                if let Ok(body) = read_bounded(&file, self.max_bytes) {
                    let description = extract_description(&body);
                    seen.push(name.clone());
                    skills.push(Skill {
                        name,
                        description,
                        path: file,
                        body,
                    });
                }
            }
        }
        skills.sort_by(|a, b| a.name.cmp(&b.name));
        skills
    }

    pub fn get(&self, name: &str) -> Result<Skill> {
        let name = name.trim();
        if !valid_skill_name(name) {
            bail!("invalid skill name `{name}`");
        }
        self.list()
            .into_iter()
            .find(|skill| skill.name == name)
            .with_context(|| format!("skill `{name}` not found"))
    }

    /// Short catalog injected into the system prompt so the model knows which
    /// skills exist and can load the full instructions with `read_skill`.
    pub fn prompt_summary(&self) -> String {
        let skills = self.list();
        if skills.is_empty() {
            return String::new();
        }
        let mut out = String::from(
            "\n\n## Available skills\nUse the `read_skill` tool to load a skill's full instructions before applying it:\n",
        );
        for skill in skills {
            if skill.description.is_empty() {
                out.push_str(&format!("- `{}`\n", skill.name));
            } else {
                out.push_str(&format!("- `{}`: {}\n", skill.name, skill.description));
            }
        }
        out
    }
}

fn valid_skill_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn read_bounded(path: &Path, max_bytes: usize) -> Result<String> {
    let meta = fs::metadata(path)?;
    if meta.len() > max_bytes as u64 {
        bail!(
            "skill file {} is too large ({} bytes, maximum {})",
            path.display(),
            meta.len(),
            max_bytes
        );
    }
    let bytes = fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn extract_description(body: &str) -> String {
    let mut lines = body.lines();
    if lines.next().map(str::trim) != Some("---") {
        return first_meaningful_line(body);
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" {
            break;
        }
        if let Some(value) = trimmed.strip_prefix("description:") {
            return value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string();
        }
    }
    first_meaningful_line(body)
}

fn first_meaningful_line(body: &str) -> String {
    body.lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && *line != "---"
                && !line.starts_with("name:")
                && !line.starts_with("description:")
        })
        .unwrap_or("")
        .trim_start_matches('#')
        .trim()
        .chars()
        .take(160)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_load_frontmatter_and_read_body() {
        let dir = tempfile::tempdir().unwrap();
        let skill_dir = dir.path().join("summarize");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: summarize\ndescription: \"Кратко пересказывает текст\"\n---\n# Инструкции\nШаг 1.\n",
        )
        .unwrap();
        fs::write(dir.path().join("plain.md"), "# Plain skill\nDo the thing.").unwrap();
        fs::write(dir.path().join("bad name.md"), "ignored").unwrap();
        let store = SkillStore::new(vec![dir.path().to_path_buf()], 10_000);
        let list = store.list();
        assert_eq!(list.len(), 2);
        assert_eq!(
            store.get("summarize").unwrap().description,
            "Кратко пересказывает текст"
        );
        assert!(store.get("plain").unwrap().body.contains("Do the thing"));
        assert!(store.get("nope").is_err());
        assert!(store.prompt_summary().contains("summarize"));
        assert!(store.get("../x").is_err());
    }
}
