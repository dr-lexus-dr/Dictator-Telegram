use crate::paths::write_atomic;
use crate::text::split_message;
use anyhow::{anyhow, bail, Context, Result};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tracing::debug;
use uuid::Uuid;

const TELEGRAM_MAX_CHARS: usize = 4000;

#[derive(Debug, Clone, Deserialize)]
pub struct TgUser {
    pub id: i64,
    #[serde(default)]
    pub is_bot: Option<bool>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
}

impl TgUser {
    pub fn display_name(&self) -> String {
        self.username
            .as_deref()
            .map(|name| format!("@{name}"))
            .or_else(|| self.first_name.clone())
            .unwrap_or_else(|| self.id.to_string())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TgChat {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TgFileInfo {
    pub file_id: String,
    #[serde(default)]
    pub file_unique_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub mime_type: Option<String>,
    #[serde(default)]
    pub file_size: Option<u64>,
    #[serde(default)]
    pub duration: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TgPhotoSize {
    pub file_id: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub file_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct TgAttachment {
    pub file_id: String,
    pub kind: &'static str,
    pub file_name: Option<String>,
    pub mime_type: Option<String>,
    pub file_size: Option<u64>,
    pub duration: Option<u64>,
}

impl TgAttachment {
    pub fn default_mime(&self) -> &'static str {
        match self.kind {
            "voice" => "audio/ogg",
            "audio" => "audio/mpeg",
            "video" | "video_note" => "video/mp4",
            "photo" => "image/jpeg",
            _ => "application/octet-stream",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self.kind {
            "voice" => "ogg",
            "audio" => match self.mime_type.as_deref() {
                Some("audio/mpeg") => "mp3",
                Some("audio/wav") | Some("audio/x-wav") => "wav",
                Some("audio/mp4") | Some("audio/m4a") => "m4a",
                Some("audio/flac") => "flac",
                Some("audio/webm") => "webm",
                Some("audio/ogg") => "ogg",
                _ => "mp3",
            },
            "video" | "video_note" => "mp4",
            "photo" => "jpg",
            _ => "bin",
        }
    }

    pub fn is_audio(&self) -> bool {
        matches!(self.kind, "voice" | "audio")
            || self.kind == "document"
                && self
                    .mime_type
                    .as_deref()
                    .map(|mime| mime.starts_with("audio/"))
                    .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct TgMessage {
    pub message_id: i64,
    pub chat: TgChat,
    #[serde(default)]
    pub from: Option<TgUser>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub caption: Option<String>,
    #[serde(default)]
    pub date: i64,
    #[serde(default)]
    pub voice: Option<TgFileInfo>,
    #[serde(default)]
    pub audio: Option<TgFileInfo>,
    #[serde(default)]
    pub document: Option<TgFileInfo>,
    #[serde(default)]
    pub video: Option<TgFileInfo>,
    #[serde(default)]
    pub video_note: Option<TgFileInfo>,
    #[serde(default)]
    pub photo: Vec<TgPhotoSize>,
}

impl TgMessage {
    pub fn chat_id(&self) -> i64 {
        self.chat.id
    }

    pub fn user_id(&self) -> Option<i64> {
        self.from
            .as_ref()
            .map(|user| user.id)
            .or(Some(self.chat.id))
    }

    pub fn is_private(&self) -> bool {
        self.chat.kind == "private"
    }

    pub fn prompt_text(&self) -> Option<&str> {
        self.text
            .as_deref()
            .or(self.caption.as_deref())
            .map(str::trim)
            .filter(|text| !text.is_empty())
    }

    pub fn attachment(&self) -> Option<TgAttachment> {
        let from_info = |info: &TgFileInfo, kind: &'static str| TgAttachment {
            file_id: info.file_id.clone(),
            kind,
            file_name: info.file_name.clone(),
            mime_type: info.mime_type.clone(),
            file_size: info.file_size,
            duration: info.duration,
        };
        if let Some(info) = &self.voice {
            return Some(from_info(info, "voice"));
        }
        if let Some(info) = &self.audio {
            return Some(from_info(info, "audio"));
        }
        if let Some(info) = &self.document {
            return Some(from_info(info, "document"));
        }
        if let Some(info) = &self.video_note {
            return Some(from_info(info, "video_note"));
        }
        if let Some(info) = &self.video {
            return Some(from_info(info, "video"));
        }
        self.photo.last().map(|photo| TgAttachment {
            file_id: photo.file_id.clone(),
            kind: "photo",
            file_name: None,
            mime_type: Some("image/jpeg".into()),
            file_size: photo.file_size,
            duration: None,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CallbackQuery {
    pub id: String,
    pub from: TgUser,
    #[serde(default)]
    pub message: Option<TgMessage>,
    #[serde(default)]
    pub data: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Update {
    pub update_id: i64,
    #[serde(default)]
    pub message: Option<TgMessage>,
    #[serde(default)]
    pub callback_query: Option<CallbackQuery>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TgFile {
    pub file_id: String,
    #[serde(default)]
    pub file_unique_id: Option<String>,
    #[serde(default)]
    pub file_size: Option<u64>,
    #[serde(default)]
    pub file_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    ok: bool,
    result: Option<T>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    error_code: Option<i64>,
}

/// Minimal Telegram Bot API client. The token is kept out of error strings.
pub struct TelegramApi {
    http: Client,
    base_url: String,
    token: String,
}

impl TelegramApi {
    pub fn new(token: impl Into<String>, api_base: &str) -> Result<Self> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(90))
            .user_agent(concat!("dictator-rs/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("failed to build Telegram HTTP client")?;
        Ok(Self {
            http,
            base_url: api_base.trim_end_matches('/').to_string(),
            token: token.into(),
        })
    }

    fn url(&self, method: &str) -> String {
        format!("{}/bot{}/{}", self.base_url, self.token, method)
    }

    fn redact(&self, text: &str) -> String {
        if self.token.is_empty() {
            text.to_string()
        } else {
            text.replace(&self.token, "<telegram-token>")
        }
    }

    async fn call<T: DeserializeOwned>(&self, method: &str, params: Value) -> Result<T> {
        let url = self.url(method);
        let resp = self
            .http
            .post(&url)
            .json(&params)
            .send()
            .await
            .map_err(|err| {
                anyhow!(
                    "Telegram {method} request failed: {}",
                    self.redact(&err.to_string())
                )
            })?;
        let status = resp.status();
        let raw = resp.text().await.map_err(|err| {
            anyhow!(
                "Telegram {method} response read failed: {}",
                self.redact(&err.to_string())
            )
        })?;
        if !status.is_success() {
            bail!(
                "Telegram {method} HTTP {status}: {}",
                self.redact(crate::text::truncate_bytes(raw.trim(), 1500).as_str())
            );
        }
        let parsed: ApiResponse<T> = serde_json::from_str(&raw).with_context(|| {
            format!(
                "invalid JSON from Telegram {method}: {}",
                self.redact(&crate::text::truncate_bytes(&raw, 500))
            )
        })?;
        if !parsed.ok {
            bail!(
                "Telegram {method} error{}: {}",
                parsed
                    .error_code
                    .map(|code| format!(" {code}"))
                    .unwrap_or_default(),
                parsed.description.unwrap_or_else(|| "unknown error".into())
            );
        }
        parsed
            .result
            .ok_or_else(|| anyhow!("Telegram {method} returned no result"))
    }

    pub async fn get_me(&self) -> Result<TgUser> {
        self.call("getMe", json!({})).await
    }

    pub async fn get_updates(&self, offset: Option<i64>, timeout_secs: u64) -> Result<Vec<Update>> {
        let mut params = json!({
            "timeout": timeout_secs,
            "allowed_updates": ["message", "callback_query"],
        });
        if let Some(offset) = offset {
            params["offset"] = json!(offset);
        }
        self.call("getUpdates", params).await
    }

    pub async fn send_chat_action(&self, chat_id: i64, action: &str) -> Result<()> {
        let _: Value = self
            .call(
                "sendChatAction",
                json!({"chat_id": chat_id, "action": action}),
            )
            .await?;
        Ok(())
    }

    pub async fn get_file(&self, file_id: &str) -> Result<TgFile> {
        self.call("getFile", json!({"file_id": file_id})).await
    }

    /// Download a file previously resolved with `get_file()` via the Bot API
    /// `/file` endpoint. The token is never included in returned errors.
    pub async fn download_file(&self, file_path: &str) -> Result<Vec<u8>> {
        let file_path = file_path.trim_start_matches('/');
        if file_path.is_empty() {
            bail!("Telegram file path is empty");
        }
        let url = format!("{}/file/bot{}/{}", self.base_url, self.token, file_path);
        let resp = self.http.get(&url).send().await.map_err(|err| {
            anyhow!(
                "Telegram file download failed: {}",
                self.redact(&err.to_string())
            )
        })?;
        let status = resp.status();
        if !status.is_success() {
            let raw = resp.text().await.unwrap_or_default();
            bail!(
                "Telegram file HTTP {status}: {}",
                self.redact(crate::text::truncate_bytes(raw.trim(), 500).as_str())
            );
        }
        let bytes = resp.bytes().await.map_err(|err| {
            anyhow!(
                "Telegram file body read failed: {}",
                self.redact(&err.to_string())
            )
        })?;
        Ok(bytes.to_vec())
    }

    pub async fn answer_callback_query(
        &self,
        callback_query_id: &str,
        text: Option<&str>,
    ) -> Result<()> {
        let mut params = json!({"callback_query_id": callback_query_id});
        if let Some(text) = text {
            params["text"] = json!(text);
        }
        let _: Value = self.call("answerCallbackQuery", params).await?;
        Ok(())
    }

    pub async fn edit_message_reply_markup(&self, chat_id: i64, message_id: i64) -> Result<()> {
        let _: Value = self
            .call(
                "editMessageReplyMarkup",
                json!({
                    "chat_id": chat_id,
                    "message_id": message_id,
                    "reply_markup": {"inline_keyboard": []},
                }),
            )
            .await?;
        Ok(())
    }

    /// Send exactly one message with an inline keyboard (used for approvals).
    pub async fn send_message_markup(
        &self,
        chat_id: i64,
        text: &str,
        reply_to: Option<i64>,
        reply_markup: Value,
    ) -> Result<TgMessage> {
        let text = crate::text::truncate_bytes(text, TELEGRAM_MAX_CHARS);
        let mut params = json!({
            "chat_id": chat_id,
            "text": text,
            "disable_web_page_preview": true,
            "reply_markup": reply_markup,
        });
        if let Some(reply_to) = reply_to {
            params["reply_to_message_id"] = json!(reply_to);
            params["allow_sending_without_reply"] = json!(true);
        }
        self.call("sendMessage", params).await
    }

    /// Send a (possibly long) text reply. Chunks are split on Unicode character
    /// boundaries and sent in order; returns the last sent message if any.
    pub async fn send_message(
        &self,
        chat_id: i64,
        text: &str,
        reply_to: Option<i64>,
    ) -> Result<Option<TgMessage>> {
        let text = if text.trim().is_empty() {
            "(empty response)"
        } else {
            text
        };
        let chunks = split_message(text, TELEGRAM_MAX_CHARS);
        let mut last = None;
        for (index, chunk) in chunks.iter().enumerate() {
            let mut params = json!({
                "chat_id": chat_id,
                "text": chunk,
                "disable_web_page_preview": true,
            });
            if index == 0 {
                if let Some(reply_to) = reply_to {
                    params["reply_to_message_id"] = json!(reply_to);
                    params["allow_sending_without_reply"] = json!(true);
                }
            }
            let message: TgMessage = self.call("sendMessage", params).await?;
            last = Some(message);
        }
        Ok(last)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PairingState {
    #[serde(default)]
    owner_id: Option<i64>,
    #[serde(default)]
    pairing_code: Option<String>,
    #[serde(default)]
    expires_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimResult {
    /// The code matched and `user_id` is now the owner.
    Claimed,
    /// There is already an owner (or this user is already the owner).
    AlreadyPaired,
    /// No pairing code is active.
    NotPairing,
    /// The code was wrong; the active code is unchanged.
    InvalidCode,
    /// The code expired and was cleared.
    Expired,
}

/// Persistent owner pairing state. The first user to send `/pair <code>`
/// before the TTL expires becomes the owner.
#[derive(Debug)]
pub struct PairingManager {
    path: PathBuf,
    state: PairingState,
    ttl_secs: u64,
}

impl PairingManager {
    pub fn load(path: PathBuf, configured_owner: Option<i64>, ttl_secs: u64) -> Result<Self> {
        let mut state = if path.exists() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read pairing state {}", path.display()))?;
            serde_json::from_slice(&raw)
                .with_context(|| format!("failed to parse pairing state {}", path.display()))?
        } else {
            PairingState::default()
        };
        if let Some(owner) = configured_owner {
            state.owner_id = Some(owner);
            state.pairing_code = None;
            state.expires_at = None;
        }
        Ok(Self {
            path,
            state,
            ttl_secs: ttl_secs.max(1),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn owner_id(&self) -> Option<i64> {
        self.state.owner_id
    }

    pub fn is_owner(&self, user_id: i64) -> bool {
        self.state.owner_id == Some(user_id)
    }

    pub fn pairing_code(&self) -> Option<&str> {
        self.state.pairing_code.as_deref()
    }

    pub fn expires_at(&self) -> Option<i64> {
        self.state.expires_at
    }

    pub fn save(&self) -> Result<()> {
        let data =
            serde_json::to_vec_pretty(&self.state).context("failed to serialize pairing state")?;
        write_atomic(&self.path, &data)
    }

    /// Generate a fresh one-time code valid for `now + ttl`. This invalidates
    /// any previous code.
    pub fn start_pairing(&mut self, now: i64) -> Result<String> {
        let code = generate_code();
        self.state.pairing_code = Some(code.clone());
        self.state.expires_at = Some(now + self.ttl_secs as i64);
        self.save()?;
        Ok(code)
    }

    /// Attempt to pair `user_id` with `code` at Unix time `now`.
    pub fn claim(&mut self, user_id: i64, code: &str, now: i64) -> Result<ClaimResult> {
        if self.state.owner_id.is_some() {
            return Ok(ClaimResult::AlreadyPaired);
        }
        let Some(expected) = self.state.pairing_code.clone() else {
            return Ok(ClaimResult::NotPairing);
        };
        let expires_at = self.state.expires_at.unwrap_or(0);
        if now >= expires_at {
            self.state.pairing_code = None;
            self.state.expires_at = None;
            self.save()?;
            return Ok(ClaimResult::Expired);
        }
        if normalize_code(code) != normalize_code(&expected) {
            return Ok(ClaimResult::InvalidCode);
        }
        self.state.owner_id = Some(user_id);
        self.state.pairing_code = None;
        self.state.expires_at = None;
        self.save()?;
        debug!(user_id, "telegram owner paired");
        Ok(ClaimResult::Claimed)
    }
}

fn normalize_code(code: &str) -> String {
    code.trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

fn generate_code() -> String {
    let raw = Uuid::new_v4().simple().to_string();
    raw[..8].to_ascii_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_happy_path_and_persistence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut manager = PairingManager::load(path.clone(), None, 600).unwrap();
        assert_eq!(manager.owner_id(), None);

        let code = manager.start_pairing(1_000).unwrap();
        assert_eq!(code.len(), 8);
        assert_eq!(manager.expires_at(), Some(1_600));
        assert_eq!(manager.pairing_code(), Some(code.as_str()));

        // Wrong code leaves pairing active.
        assert_eq!(
            manager.claim(42, "WRONG123", 1_100).unwrap(),
            ClaimResult::InvalidCode
        );
        assert_eq!(manager.owner_id(), None);
        assert!(manager.pairing_code().is_some());

        // Codes are case-insensitive and tolerate whitespace.
        let messy = format!("  {}  ", code.to_ascii_lowercase());
        assert_eq!(
            manager.claim(42, &messy, 1_200).unwrap(),
            ClaimResult::Claimed
        );
        assert_eq!(manager.owner_id(), Some(42));
        assert!(manager.is_owner(42));
        assert_eq!(manager.pairing_code(), None);

        // Persisted owner survives reload.
        let mut reloaded = PairingManager::load(path.clone(), None, 600).unwrap();
        assert_eq!(reloaded.owner_id(), Some(42));
        assert_eq!(
            reloaded.claim(99, &code, 1_300).unwrap(),
            ClaimResult::AlreadyPaired
        );

        // Configured owner overrides the file.
        let configured = PairingManager::load(path, Some(7), 600).unwrap();
        assert_eq!(configured.owner_id(), Some(7));
    }

    #[test]
    fn expired_code_is_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut manager = PairingManager::load(path, None, 60).unwrap();
        let code = manager.start_pairing(1_000).unwrap();
        assert_eq!(
            manager.claim(1, &code, 1_060).unwrap(),
            ClaimResult::Expired
        );
        assert_eq!(manager.owner_id(), None);
        assert_eq!(manager.pairing_code(), None);
        assert_eq!(
            manager.claim(1, &code, 1_061).unwrap(),
            ClaimResult::NotPairing
        );
    }

    #[test]
    fn no_code_means_not_pairing() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = PairingManager::load(dir.path().join("state.json"), None, 60).unwrap();
        assert_eq!(
            manager.claim(1, "ANYTHING", 1_000).unwrap(),
            ClaimResult::NotPairing
        );
    }

    #[test]
    fn new_code_replaces_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut manager = PairingManager::load(path, None, 600).unwrap();
        let first = manager.start_pairing(1_000).unwrap();
        let second = manager.start_pairing(1_001).unwrap();
        assert_ne!(first, second);
        assert_eq!(
            manager.claim(1, &first, 1_002).unwrap(),
            ClaimResult::InvalidCode
        );
        assert_eq!(
            manager.claim(1, &second, 1_002).unwrap(),
            ClaimResult::Claimed
        );
    }

    #[test]
    fn parses_voice_attachment_and_callback_updates() {
        let update: Update = serde_json::from_value(json!({
            "update_id": 10,
            "message": {
                "message_id": 5,
                "chat": {"id": 1, "type": "private"},
                "from": {"id": 1},
                "date": 100,
                "caption": "расшифруй",
                "voice": {"file_id": "voice-1", "duration": 3, "mime_type": "audio/ogg", "file_size": 42}
            }
        }))
        .unwrap();
        let message = update.message.unwrap();
        assert_eq!(message.prompt_text(), Some("расшифруй"));
        let attachment = message.attachment().unwrap();
        assert_eq!(attachment.kind, "voice");
        assert!(attachment.is_audio());

        let callback: Update = serde_json::from_value(json!({
            "update_id": 11,
            "callback_query": {
                "id": "cb-1",
                "from": {"id": 1},
                "data": "approve:abc",
                "message": {"message_id": 6, "chat": {"id": 1, "type": "private"}, "date": 101}
            }
        }))
        .unwrap();
        let callback = callback.callback_query.unwrap();
        assert_eq!(callback.data.as_deref(), Some("approve:abc"));
    }

    #[test]
    fn redacts_token_in_errors() {
        let api = TelegramApi::new("123:secret-token", "https://api.telegram.org").unwrap();
        let redacted = api.redact("failed posting to /bot123:secret-token/getMe");
        assert!(!redacted.contains("secret-token"));
        assert!(redacted.contains("<telegram-token>"));
    }
}
