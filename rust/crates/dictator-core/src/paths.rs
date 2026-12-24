use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Effective config file path.
/// Priority: `DICTATOR_CONFIG` > `DICTATOR_HOME/config.toml` > platform config dir.
pub fn default_config_path() -> PathBuf {
    if let Some(v) = env_path("DICTATOR_CONFIG") {
        return v;
    }
    if let Some(home) = env_path("DICTATOR_HOME") {
        return home.join("config.toml");
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("dictator")
        .join("config.toml")
}

/// Directory for sessions, bot state and the default tool workspace.
/// `DICTATOR_HOME` puts data under `<home>/data`.
pub fn data_dir() -> PathBuf {
    if let Some(home) = env_path("DICTATOR_HOME") {
        return home.join("data");
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("dictator")
}

pub fn sessions_file() -> PathBuf {
    data_dir().join("sessions.json")
}

pub fn state_file() -> PathBuf {
    data_dir().join("state.json")
}

pub fn default_workspace_dir() -> PathBuf {
    data_dir().join("workspace")
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Write a file via a temporary sibling + rename so a crash cannot leave a
/// half-written JSON/TOML file behind.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let tmp = path.with_file_name(format!(".{}.tmp-{}", name, std::process::id()));
    fs::write(&tmp, data).with_context(|| format!("failed to write {}", tmp.display()))?;

    #[cfg(windows)]
    if path.exists() {
        // std::fs::rename on Windows fails when the destination exists.
        let _ = fs::remove_file(path);
    }

    if let Err(err) = fs::rename(&tmp, path) {
        // Fallback for filesystems where rename across open handles is denied.
        fs::copy(&tmp, path).with_context(|| format!("failed to replace {}", path.display()))?;
        let _ = fs::remove_file(&tmp);
        tracing::debug!(
            "atomic rename failed ({}), used copy fallback for {}",
            err,
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_creates_parents_and_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("state.json");
        write_atomic(&path, b"one").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"one");
        write_atomic(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
    }
}
