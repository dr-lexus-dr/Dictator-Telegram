use crate::config::TranscriptionConfig;
use anyhow::{anyhow, bail, Context, Result};
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::Deserialize;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

#[derive(Debug, Deserialize)]
struct TranscriptionResponse {
    text: String,
}

pub fn resolved_api_key(config: &TranscriptionConfig, fallback: Option<String>) -> Option<String> {
    if let Some(name) = config.api_key_env.as_deref() {
        if let Ok(value) = std::env::var(name) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .or(fallback)
}

/// Transcribe an audio file with either an OpenAI-compatible transcription
/// endpoint or a user-configured local command.
pub async fn transcribe_file(
    config: &TranscriptionConfig,
    fallback_api_key: Option<String>,
    path: &Path,
) -> Result<String> {
    if !config.enabled {
        bail!("transcription is disabled in [transcription]");
    }
    let bytes = tokio::fs::read(path)
        .await
        .with_context(|| format!("failed to read audio file {}", path.display()))?;
    if bytes.is_empty() {
        bail!("audio file is empty");
    }
    if bytes.len() > config.max_bytes.max(1) {
        bail!(
            "audio file is too large ({} bytes, maximum {})",
            bytes.len(),
            config.max_bytes
        );
    }
    match config.provider.trim().to_ascii_lowercase().as_str() {
        "whisper_rs" | "whisper-rs" | "offline" | "ggml" => {
            crate::offline_stt::transcribe_offline_wav(
                &config.offline_model,
                path,
                config.language.as_deref(),
            )
            .await
        }
        "local" | "command" => transcribe_local(config, path).await,
        "openai" | "whisper" | "api" => {
            transcribe_openai(config, fallback_api_key, path, bytes).await
        }
        other => bail!(
            "unknown transcription provider '{other}' (expected openai, whisper_rs, or local)"
        ),
    }
}

async fn transcribe_openai(
    config: &TranscriptionConfig,
    fallback_api_key: Option<String>,
    path: &Path,
    bytes: Vec<u8>,
) -> Result<String> {
    let base = config
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("https://api.openai.com/v1")
        .trim_end_matches('/');
    let url = format!("{base}/audio/transcriptions");
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "audio.ogg".to_string());
    let mime = mime_for(&file_name);
    let part = Part::bytes(bytes)
        .file_name(file_name)
        .mime_str(mime)
        .context("invalid audio MIME type")?;
    let form = Form::new()
        .part("file", part)
        .text("model", config.model.clone());
    let client = Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs.max(5)))
        .connect_timeout(Duration::from_secs(20))
        .user_agent(concat!("dictator-rs/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("failed to build transcription HTTP client")?;
    let mut request = client.post(&url).multipart(form);
    if let Some(key) = resolved_api_key(config, fallback_api_key) {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .await
        .context("transcription request failed")?;
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if !status.is_success() {
        bail!(
            "transcription API error (HTTP {status}): {}",
            crate::text::truncate_bytes(body.trim(), 1500)
        );
    }
    if let Ok(parsed) = serde_json::from_str::<TranscriptionResponse>(&body) {
        return Ok(parsed.text.trim().to_string());
    }
    // Some OpenAI-compatible servers return plain text.
    Ok(body.trim().to_string())
}

async fn transcribe_local(config: &TranscriptionConfig, path: &Path) -> Result<String> {
    let template = config
        .local_command
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .context("[transcription].local_command is not configured")?;
    let input = path.to_string_lossy();
    let quoted = shell_quote(&input);
    let command = if template.contains("{input}") {
        template.replace("{input}", &quoted)
    } else {
        format!("{template} {quoted}")
    };
    let mut cmd = local_shell_command(&command);
    let output = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(Duration::from_secs(config.timeout_secs.max(1)), output)
        .await
        .map_err(|_| anyhow!("local transcription timed out"))?
        .context("failed to start local transcription command")?;
    if !output.status.success() {
        bail!(
            "local transcription failed ({}): {}",
            output.status,
            crate::text::truncate_bytes(&String::from_utf8_lossy(&output.stderr), 1500)
        );
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        bail!("local transcription produced no output");
    }
    Ok(text)
}

fn local_shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        // `cmd.exe` does not follow CRT quoting rules; passing the whole command
        // through normal args breaks quoted paths containing spaces.
        let mut cmd = Command::new("cmd");
        cmd.raw_arg(format!("/C {command}"));
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    }
}

fn shell_quote(value: &str) -> String {
    if cfg!(windows) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn mime_for(file_name: &str) -> &'static str {
    match file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "mp4" => "audio/mp4",
        "flac" => "audio/flac",
        "webm" => "audio/webm",
        "oga" | "ogg" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_command_receives_quoted_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("my audio.ogg");
        tokio::fs::write(&file, b"fake").await.unwrap();
        #[cfg(unix)]
        let (command, expected) = (
            "printf 'heard:%s' {input}",
            format!("heard:{}", file.display()),
        );
        #[cfg(windows)]
        let (command, expected) = ("type {input}", "fake".to_string());
        let cfg = TranscriptionConfig {
            provider: "local".into(),
            local_command: Some(command.into()),
            ..TranscriptionConfig::default()
        };
        let text = transcribe_file(&cfg, None, &file).await.unwrap();
        assert_eq!(text, expected);
    }
}
