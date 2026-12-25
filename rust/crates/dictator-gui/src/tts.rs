use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use dictator_core::Config;
use std::io::Cursor;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Cross-platform, zero-extra-dependency Text-to-Speech controller for Pocket Jarvis.
///
/// Supports two engines:
/// - `system` (offline, zero API key): Windows `System.Speech` via PowerShell, Linux `spd-say` / `espeak-ng` / `espeak`.
/// - `openai` (neural voice): OpenAI-compatible `/audio/speech` (`response_format = "wav"`) played directly via `cpal` + `hound`.
#[derive(Clone, Default)]
pub struct TtsController {
    cancel_flag: Arc<AtomicBool>,
    active_child: Arc<Mutex<Option<Child>>>,
}

impl TtsController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn stop(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.active_child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    /// Speaks `raw_text` using the configured TTS provider, stopping any previous speech first.
    pub async fn speak(&self, config: &Config, raw_text: &str) -> Result<()> {
        self.stop();
        let cleaned = strip_markdown_for_speech(raw_text);
        if cleaned.is_empty() {
            return Ok(());
        }

        self.cancel_flag.store(false, Ordering::SeqCst);

        if config.ui.tts_provider == "openai" {
            if let Some(api_key) = config.resolved_api_key() {
                let base_url = config
                    .base_url
                    .clone()
                    .unwrap_or_else(|| config.provider.default_base_url().to_string());
                let voice = if config.ui.tts_voice.trim().is_empty() {
                    "onyx".to_string()
                } else {
                    config.ui.tts_voice.clone()
                };
                if let Ok(wav_bytes) =
                    fetch_openai_tts_wav(&base_url, &api_key, &voice, &cleaned).await
                {
                    let flag = self.cancel_flag.clone();
                    return tokio::task::spawn_blocking(move || play_wav_bytes(&wav_bytes, flag))
                        .await
                        .context("TTS audio playback task panicked")?;
                }
            }
        }

        // Default or fallback: zero-dependency offline system speech synthesizer
        let flag = self.cancel_flag.clone();
        let child_slot = self.active_child.clone();
        tokio::task::spawn_blocking(move || speak_with_os_tts(&cleaned, flag, child_slot))
            .await
            .context("OS TTS task panicked")?
    }
}

/// Cleans markdown formatting and long code blocks so Jarvis speaks naturally.
pub fn strip_markdown_for_speech(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_code_block = false;
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            if in_code_block {
                out.push_str(" (code snippet omitted) ");
            }
            continue;
        }
        if in_code_block {
            continue;
        }
        let clean_line = trimmed
            .trim_start_matches('#')
            .trim_start_matches(['-', '*', '>'])
            .replace("**", "")
            .replace("__", "")
            .replace('`', "");
        let clean_line = clean_line.trim();
        if !clean_line.is_empty() {
            out.push_str(clean_line);
            out.push(' ');
        }
    }
    // Keep speech crisp and bounded (max ~1200 chars)
    let trimmed = out.trim();
    if trimmed.chars().count() > 1200 {
        trimmed.chars().take(1200).collect()
    } else {
        trimmed.to_string()
    }
}

async fn fetch_openai_tts_wav(
    base_url: &str,
    api_key: &str,
    voice: &str,
    text: &str,
) -> Result<Vec<u8>> {
    let url = format!("{}/audio/speech", base_url.trim_end_matches('/'));
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let body = serde_json::json!({
        "model": "tts-1",
        "input": text,
        "voice": voice,
        "response_format": "wav",
    });
    let resp = client
        .post(&url)
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await
        .context("failed to call OpenAI /audio/speech")?;
    if !resp.status().is_success() {
        return Err(anyhow!("OpenAI TTS returned HTTP {}", resp.status()));
    }
    Ok(resp.bytes().await?.to_vec())
}

fn play_wav_bytes(wav_bytes: &[u8], cancel_flag: Arc<AtomicBool>) -> Result<()> {
    let mut reader = hound::WavReader::new(Cursor::new(wav_bytes))
        .context("failed to decode WAV audio from TTS response")?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let max_val = ((1_i64 << (spec.bits_per_sample.saturating_sub(1))) - 1).max(1) as f32;
            reader
                .samples::<i32>()
                .filter_map(Result::ok)
                .map(|s| (s as f32 / max_val).clamp(-1.0, 1.0))
                .collect()
        }
        hound::SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
    };
    if samples.is_empty() {
        return Ok(());
    }

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow!("no default audio output device found"))?;
    let out_config = device.default_output_config()?;
    let out_channels = out_config.channels() as usize;
    let out_rate = out_config.sample_rate().0;

    // Simple nearest-neighbor resample + channel expansion to device default config
    let src_channels = spec.channels.max(1) as usize;
    let src_frames = samples.len() / src_channels;
    let ratio = spec.sample_rate as f64 / out_rate.max(1) as f64;
    let out_frames = ((src_frames as f64) / ratio).ceil() as usize;

    let mut interleaved = Vec::with_capacity(out_frames * out_channels);
    for f in 0..out_frames {
        let src_f = ((f as f64 * ratio) as usize).min(src_frames.saturating_sub(1));
        for ch in 0..out_channels {
            let src_ch = ch % src_channels;
            interleaved.push(samples[src_f * src_channels + src_ch]);
        }
    }

    let cursor = Arc::new(Mutex::new(0usize));
    let done = Arc::new(AtomicBool::new(false));
    let data = Arc::new(interleaved);

    let err_fn = |err| tracing::warn!("TTS cpal playback error: {err}");
    let stream_cfg: cpal::StreamConfig = out_config.clone().into();
    let stream = match out_config.sample_format() {
        cpal::SampleFormat::F32 => {
            let cur = cursor.clone();
            let d = data.clone();
            let dn = done.clone();
            let cf = cancel_flag.clone();
            device.build_output_stream(
                &stream_cfg,
                move |out: &mut [f32], _| {
                    if cf.load(Ordering::Relaxed) {
                        out.fill(0.0);
                        dn.store(true, Ordering::Relaxed);
                        return;
                    }
                    let mut idx = cur.lock().unwrap_or_else(|e| e.into_inner());
                    for slot in out.iter_mut() {
                        if *idx < d.len() {
                            *slot = d[*idx];
                            *idx += 1;
                        } else {
                            *slot = 0.0;
                            dn.store(true, Ordering::Relaxed);
                        }
                    }
                },
                err_fn,
                None,
            )?
        }
        cpal::SampleFormat::I16 => {
            let cur = cursor.clone();
            let d = data.clone();
            let dn = done.clone();
            let cf = cancel_flag.clone();
            device.build_output_stream(
                &stream_cfg,
                move |out: &mut [i16], _| {
                    if cf.load(Ordering::Relaxed) {
                        out.fill(0);
                        dn.store(true, Ordering::Relaxed);
                        return;
                    }
                    let mut idx = cur.lock().unwrap_or_else(|e| e.into_inner());
                    for slot in out.iter_mut() {
                        if *idx < d.len() {
                            *slot = (d[*idx] * i16::MAX as f32) as i16;
                            *idx += 1;
                        } else {
                            *slot = 0;
                            dn.store(true, Ordering::Relaxed);
                        }
                    }
                },
                err_fn,
                None,
            )?
        }
        _ => return Err(anyhow!("unsupported audio output sample format")),
    };

    stream.play()?;
    while !done.load(Ordering::Relaxed) && !cancel_flag.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    drop(stream);
    Ok(())
}

fn speak_with_os_tts(
    text: &str,
    cancel_flag: Arc<AtomicBool>,
    child_slot: Arc<Mutex<Option<Child>>>,
) -> Result<()> {
    if cancel_flag.load(Ordering::Relaxed) {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    let spawned = Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-Command",
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Speak($env:DICTATOR_TTS_TEXT)",
        ])
        .env("DICTATOR_TTS_TEXT", text)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(target_os = "linux")]
    let spawned = Command::new("spd-say")
        .args(["-w", "--", text])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .or_else(|_| {
            Command::new("espeak-ng")
                .args(["--", text])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        })
        .or_else(|_| {
            Command::new("espeak")
                .args(["--", text])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        });

    #[cfg(target_os = "macos")]
    let spawned = Command::new("say")
        .args(["--", text])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    let spawned: std::io::Result<Child> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "system TTS unsupported on this platform",
    ));

    let child = spawned.map_err(|err| {
        anyhow!(
            "No system TTS engine found ({err}). On Linux install `speech-dispatcher` or `espeak-ng`, or switch TTS to OpenAI in Dictation settings."
        )
    })?;

    if let Ok(mut guard) = child_slot.lock() {
        *guard = Some(child);
    }

    loop {
        if cancel_flag.load(Ordering::Relaxed) {
            if let Ok(mut guard) = child_slot.lock() {
                if let Some(mut c) = guard.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
            return Ok(());
        }
        let finished = {
            let mut guard = child_slot.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = guard.as_mut() {
                matches!(c.try_wait(), Ok(Some(_)) | Err(_))
            } else {
                true
            }
        };
        if finished {
            if let Ok(mut guard) = child_slot.lock() {
                *guard = None;
            }
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_markdown_cleans_formatting_and_code_blocks() {
        let src = "## Summary\n- **Done**: fixed `main.rs`\n```rust\nfn main() {}\n```\nReady!";
        let cleaned = strip_markdown_for_speech(src);
        assert!(cleaned.contains("Summary"));
        assert!(cleaned.contains("Done: fixed main.rs"));
        assert!(cleaned.contains("code snippet omitted"));
        assert!(cleaned.contains("Ready!"));
        assert!(!cleaned.contains("fn main"));
    }
}
