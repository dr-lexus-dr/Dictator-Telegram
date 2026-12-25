use crate::paths::write_atomic_private;
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct VaultFile {
    /// Secret name -> base64(nonce || ciphertext), encrypted with AAD = name.
    values: BTreeMap<String, String>,
}

/// Encrypted local secret store. Values are XChaCha20-Poly1305 encrypted at
/// rest with a random 256-bit key kept in a separate permissions-restricted
/// file. The secret name is bound as associated data.
#[derive(Clone)]
pub struct SecretVault {
    key_path: PathBuf,
    values_path: PathBuf,
    key: Arc<[u8; KEY_LEN]>,
    values: Arc<Mutex<VaultFile>>,
}

impl SecretVault {
    pub fn load(key_path: PathBuf, values_path: PathBuf) -> Result<Self> {
        let key_vec = load_or_create_key(&key_path)?;
        let key: [u8; KEY_LEN] = key_vec
            .try_into()
            .map_err(|_| anyhow!("invalid vault key length"))?;
        let file = if values_path.exists() {
            let raw = fs::read(&values_path)
                .with_context(|| format!("failed to read vault {}", values_path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse vault {}", values_path.display()))?
        } else {
            VaultFile::default()
        };
        let _cipher = XChaCha20Poly1305::new_from_slice(&key)
            .map_err(|_| anyhow!("invalid vault key length"))?;
        Ok(Self {
            key_path,
            values_path,
            key: Arc::new(key),
            values: Arc::new(Mutex::new(file)),
        })
    }

    pub fn key_path(&self) -> &Path {
        &self.key_path
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        let name = validate_name(name)?;
        if value.is_empty() {
            bail!("secret value must not be empty");
        }
        let cipher = XChaCha20Poly1305::new_from_slice(self.key.as_ref())
            .map_err(|_| anyhow!("invalid vault key length"))?;
        let mut nonce = [0u8; NONCE_LEN];
        getrandom::getrandom(&mut nonce)
            .map_err(|err| anyhow!("failed to generate nonce: {err}"))?;
        let ciphertext = cipher
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: value.as_bytes(),
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| anyhow!("failed to encrypt secret"))?;
        let mut blob = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        blob.extend_from_slice(&nonce);
        blob.extend_from_slice(&ciphertext);
        let mut guard = self
            .values
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.values.insert(name.to_string(), B64.encode(blob));
        self.save(&guard)
    }

    pub fn get(&self, name: &str) -> Result<String> {
        let name = validate_name(name)?;
        let encoded = {
            let guard = self
                .values
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard
                .values
                .get(&name)
                .cloned()
                .ok_or_else(|| anyhow!("secret `{name}` not found"))?
        };
        self.decrypt_entry(&name, &encoded)
    }

    fn decrypt_entry(&self, name: &str, encoded: &str) -> Result<String> {
        let blob = B64
            .decode(encoded)
            .context("vault value is not valid base64")?;
        if blob.len() <= NONCE_LEN {
            bail!("vault value is truncated");
        }
        let (nonce, ciphertext) = blob.split_at(NONCE_LEN);
        let cipher = XChaCha20Poly1305::new_from_slice(self.key.as_ref())
            .map_err(|_| anyhow!("invalid vault key length"))?;
        let plaintext = cipher
            .decrypt(
                XNonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: name.as_bytes(),
                },
            )
            .map_err(|_| anyhow!("failed to decrypt secret `{name}` (vault or key tampered)"))?;
        String::from_utf8(plaintext).context("decrypted secret is not UTF-8")
    }

    /// Replace occurrences of any stored vault secret (length >= 4) in `text`
    /// with `<secret>`, without re-reading the key file from disk.
    pub fn redact_text(&self, text: &str) -> String {
        let entries: Vec<(String, String)> = {
            let guard = self
                .values
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard.values.is_empty() {
                return text.to_string();
            }
            guard
                .values
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        let mut output = text.to_string();
        for (name, encoded) in entries {
            if let Ok(secret) = self.decrypt_entry(&name, &encoded) {
                let secret = secret.trim();
                if secret.len() >= 4 && output.contains(secret) {
                    output = output.replace(secret, "<secret>");
                }
            }
        }
        output
    }

    pub fn delete(&self, name: &str) -> Result<bool> {
        let name = validate_name(name)?;
        let mut guard = self
            .values
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let removed = guard.values.remove(&name).is_some();
        if removed {
            self.save(&guard)?;
        }
        Ok(removed)
    }

    pub fn list(&self) -> Vec<String> {
        let guard = self
            .values
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.values.keys().cloned().collect()
    }

    fn save(&self, file: &VaultFile) -> Result<()> {
        let data = serde_json::to_vec_pretty(file).context("failed to serialize vault")?;
        write_atomic_private(&self.values_path, &data)?;
        restrict_permissions(&self.values_path)?;
        Ok(())
    }
}

fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 128 {
        bail!("secret name must be 1..=128 characters");
    }
    if name.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("secret name must not contain whitespace or control characters");
    }
    Ok(name.to_string())
}

fn load_or_create_key(path: &Path) -> Result<Vec<u8>> {
    if path.exists() {
        let key = fs::read(path)
            .with_context(|| format!("failed to read vault key {}", path.display()))?;
        if key.len() != KEY_LEN {
            bail!("vault key {} has invalid length", path.display());
        }
        restrict_permissions(path)?;
        return Ok(key);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create vault directory {}", parent.display()))?;
        restrict_dir_permissions(parent)?;
    }
    let mut key = vec![0u8; KEY_LEN];
    getrandom::getrandom(&mut key).map_err(|err| anyhow!("failed to generate vault key: {err}"))?;

    #[cfg(unix)]
    let options = {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        options
    };
    #[cfg(not(unix))]
    let options = {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        options
    };

    match options.open(path) {
        Ok(mut file) => {
            file.write_all(&key)
                .with_context(|| format!("failed to write vault key {}", path.display()))?;
            file.sync_all().ok();
        }
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            let existing = fs::read(path)?;
            if existing.len() != KEY_LEN {
                bail!("vault key {} has invalid length", path.display());
            }
            return Ok(existing);
        }
        Err(err) => {
            return Err(err)
                .with_context(|| format!("failed to create vault key {}", path.display()));
        }
    }
    restrict_permissions(path)?;
    Ok(key)
}

fn restrict_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o600);
        fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn restrict_dir_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o700);
        fs::set_permissions(path, perms)?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_encrypted_roundtrip_and_tamper_detected() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("secrets.key");
        let values = dir.path().join("secrets.json");
        let vault = SecretVault::load(key.clone(), values.clone()).unwrap();
        vault.set("OPENAI_API_KEY", "sk-test-123").unwrap();
        assert_eq!(vault.get("OPENAI_API_KEY").unwrap(), "sk-test-123");
        assert_eq!(vault.list(), vec!["OPENAI_API_KEY"]);
        let raw = fs::read_to_string(&values).unwrap();
        assert!(!raw.contains("sk-test-123"));

        let reloaded = SecretVault::load(key, values.clone()).unwrap();
        assert_eq!(reloaded.get("OPENAI_API_KEY").unwrap(), "sk-test-123");
        assert!(reloaded.delete("OPENAI_API_KEY").unwrap());
        assert!(reloaded.get("OPENAI_API_KEY").is_err());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.path().join("secrets.key"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn secret_is_bound_to_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let key = dir.path().join("secrets.key");
        let values = dir.path().join("secrets.json");
        let vault = SecretVault::load(key, values.clone()).unwrap();
        vault.set("A", "value-a").unwrap();
        let mut file: VaultFile = serde_json::from_slice(&fs::read(&values).unwrap()).unwrap();
        let blob = file.values.remove("A").unwrap();
        file.values.insert("B".into(), blob);
        fs::write(&values, serde_json::to_vec(&file).unwrap()).unwrap();
        let reloaded = SecretVault::load(dir.path().join("secrets.key"), values).unwrap();
        assert!(reloaded.get("B").is_err());
    }

    #[test]
    fn redact_text_masks_stored_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let vault = SecretVault::load(
            dir.path().join("secrets.key"),
            dir.path().join("secrets.json"),
        )
        .unwrap();
        vault.set("API_TOKEN", "tok-super-secret-99").unwrap();
        let clean = vault.redact_text("header: Bearer tok-super-secret-99 ok");
        assert_eq!(clean, "header: Bearer <secret> ok");
    }
}
