use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// Metadata for a curated official GGML Whisper model downloadable directly in Dictator.
#[derive(Debug, Clone, Copy)]
pub struct WhisperModelSpec {
    pub id: &'static str,
    pub filename: &'static str,
    pub label: &'static str,
    pub size_mb: u32,
    pub url: &'static str,
}

pub const WHISPER_MODELS: &[WhisperModelSpec] = &[
    WhisperModelSpec {
        id: "tiny",
        filename: "ggml-tiny.bin",
        label: "Whisper Tiny (Multilingual · Fastest)",
        size_mb: 75,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin",
    },
    WhisperModelSpec {
        id: "base",
        filename: "ggml-base.bin",
        label: "Whisper Base (Multilingual · Balanced)",
        size_mb: 142,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
    },
    WhisperModelSpec {
        id: "small",
        filename: "ggml-small.bin",
        label: "Whisper Small (Multilingual · High Accuracy)",
        size_mb: 466,
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
    },
    WhisperModelSpec {
        id: "large-v3-turbo-q5",
        filename: "ggml-large-v3-turbo-q5_0.bin",
        label: "Whisper Large v3 Turbo Q5 (Best EN/RU)",
        size_mb: 574,
        url:
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin",
    },
];

/// Returns true when this binary was compiled with embedded `whisper-rs` GGML support.
pub const fn is_compiled_in() -> bool {
    cfg!(feature = "offline-whisper")
}

pub fn models_dir() -> PathBuf {
    paths::data_dir().join("models")
}

pub fn model_path(filename: &str) -> PathBuf {
    let clean = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ggml-base.bin");
    models_dir().join(clean)
}

pub fn is_model_installed(filename: &str) -> bool {
    let p = model_path(filename);
    std::fs::metadata(&p)
        .map(|m| m.is_file() && m.len() > 1_000_000)
        .unwrap_or(false)
}

pub fn find_model_spec(filename: &str) -> Option<&'static WhisperModelSpec> {
    WHISPER_MODELS
        .iter()
        .find(|m| m.filename == filename || m.id == filename)
}

pub fn delete_model(filename: &str) -> Result<bool> {
    let p = model_path(filename);
    clear_model_cache();
    if p.exists() {
        std::fs::remove_file(&p)
            .with_context(|| format!("failed to delete model {}", p.display()))?;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Drops any cached in-memory `whisper-rs` GGML model context.
pub fn clear_model_cache() {
    #[cfg(feature = "offline-whisper")]
    if let Some(slot) = WHISPER_CACHE.get() {
        if let Ok(mut guard) = slot.lock() {
            *guard = None;
        }
    }
}

/// Streams a GGML Whisper model from Hugging Face into `<data_dir>/models/<filename>`
/// using an atomic `.part` rename and reporting `(downloaded_bytes, total_bytes)`.
pub async fn download_model<F>(spec: &WhisperModelSpec, mut on_progress: F) -> Result<PathBuf>
where
    F: FnMut(u64, u64) + Send,
{
    let dir = models_dir();
    tokio::fs::create_dir_all(&dir)
        .await
        .with_context(|| format!("failed to create models directory {}", dir.display()))?;
    let final_path = dir.join(spec.filename);
    let part_path = dir.join(format!("{}.part", spec.filename));

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(1800))
        .connect_timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("dictator-rs/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("failed to build model download HTTP client")?;

    let mut resp = client
        .get(spec.url)
        .send()
        .await
        .with_context(|| format!("failed to download {}", spec.url))?;
    if !resp.status().is_success() {
        bail!("model download failed with HTTP {}", resp.status());
    }

    let total = resp
        .content_length()
        .unwrap_or(spec.size_mb as u64 * 1024 * 1024);
    let mut file = tokio::fs::File::create(&part_path)
        .await
        .with_context(|| format!("failed to create {}", part_path.display()))?;

    let mut downloaded = 0u64;
    while let Some(bytes) = resp
        .chunk()
        .await
        .context("error while streaming Whisper model download")?
    {
        file.write_all(&bytes).await?;
        downloaded += bytes.len() as u64;
        on_progress(downloaded, total);
    }
    file.flush().await?;
    drop(file);

    tokio::fs::rename(&part_path, &final_path)
        .await
        .with_context(|| format!("failed to finalize model {}", final_path.display()))?;
    Ok(final_path)
}

/// Decodes any PCM/float WAV file into Whisper's required 16 kHz mono `f32` PCM (`-1.0..=1.0`).
pub fn decode_wav_to_16k_mono_f32(wav_path: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(wav_path)
        .with_context(|| format!("failed to open WAV file {}", wav_path.display()))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let src_rate = spec.sample_rate.max(1);

    let interleaved: Vec<f32> = match spec.sample_format {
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

    if interleaved.is_empty() {
        bail!("WAV file contains no audio samples");
    }

    // Downmix to mono
    let frame_count = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frame_count);
    for f in 0..frame_count {
        let mut sum = 0.0_f32;
        for ch in 0..channels {
            sum += interleaved[f * channels + ch];
        }
        mono.push(sum / channels as f32);
    }

    // Resample to 16,000 Hz using linear interpolation
    if src_rate == 16_000 {
        return Ok(mono);
    }
    let ratio = src_rate as f64 / 16_000.0;
    let out_len = ((mono.len() as f64) / ratio).floor().max(1.0) as usize;
    let mut resampled = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let src_pos = i as f64 * ratio;
        let idx0 = (src_pos.floor() as usize).min(mono.len() - 1);
        let idx1 = (idx0 + 1).min(mono.len() - 1);
        let frac = (src_pos - idx0 as f64) as f32;
        resampled.push(mono[idx0] * (1.0 - frac) + mono[idx1] * frac);
    }
    Ok(resampled)
}

#[cfg(feature = "offline-whisper")]
struct CachedWhisper {
    path: PathBuf,
    file_len: u64,
    modified: Option<std::time::SystemTime>,
    ctx: std::sync::Arc<whisper_rs::WhisperContext>,
}

#[cfg(feature = "offline-whisper")]
static WHISPER_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<CachedWhisper>>> =
    std::sync::OnceLock::new();

#[cfg(feature = "offline-whisper")]
fn get_or_load_whisper_context(
    resolved_model: &Path,
) -> Result<std::sync::Arc<whisper_rs::WhisperContext>> {
    let meta = std::fs::metadata(resolved_model)
        .with_context(|| format!("failed to stat Whisper model {}", resolved_model.display()))?;
    let file_len = meta.len();
    let modified = meta.modified().ok();
    let cache = WHISPER_CACHE.get_or_init(|| std::sync::Mutex::new(None));

    {
        let guard = cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(cached) = guard.as_ref() {
            if cached.path == resolved_model
                && cached.file_len == file_len
                && cached.modified == modified
            {
                return Ok(cached.ctx.clone());
            }
        }
    }

    let model_str = resolved_model
        .to_str()
        .ok_or_else(|| anyhow!("Whisper model path is not valid UTF-8"))?;
    let ctx = std::sync::Arc::new(
        whisper_rs::WhisperContext::new_with_params(
            model_str,
            whisper_rs::WhisperContextParameters::default(),
        )
        .map_err(|err| anyhow!("failed to initialize whisper-rs context: {err}"))?,
    );

    let mut guard = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(CachedWhisper {
        path: resolved_model.to_path_buf(),
        file_len,
        modified,
        ctx: ctx.clone(),
    });
    Ok(ctx)
}

/// Runs 100% offline embedded GGML speech recognition via `whisper-rs` (zero external binaries).
/// Loaded GGML weights are cached in memory across dictations to avoid reloading hundreds of MB.
#[cfg(feature = "offline-whisper")]
pub async fn transcribe_offline_wav(
    model_filename: &str,
    wav_path: &Path,
    language: Option<&str>,
) -> Result<String> {
    let resolved_model = if Path::new(model_filename).is_file() {
        PathBuf::from(model_filename)
    } else {
        model_path(model_filename)
    };
    if !resolved_model.is_file() {
        bail!(
            "Offline Whisper model '{}' is not downloaded yet (expected at {}). Download it in Dictation → Offline Whisper Models.",
            model_filename,
            resolved_model.display()
        );
    }

    let wav_owned = wav_path.to_path_buf();
    let lang_owned = language
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("auto"))
        .map(ToOwned::to_owned);

    tokio::task::spawn_blocking(move || -> Result<String> {
        let pcm = decode_wav_to_16k_mono_f32(&wav_owned)?;
        let ctx = get_or_load_whisper_context(&resolved_model)?;

        let mut state = ctx
            .create_state()
            .map_err(|err| anyhow!("failed to create whisper-rs state: {err}"))?;

        let mut params =
            whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 8))
            .unwrap_or(4);
        params.set_n_threads(threads as i32);
        params.set_translate(false);
        params.set_language(lang_owned.as_deref());
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        state
            .full(params, &pcm)
            .map_err(|err| anyhow!("whisper-rs transcription failed: {err}"))?;

        let mut out = String::new();
        for segment in state.as_iter() {
            if let Ok(seg_text) = segment.to_str() {
                out.push_str(seg_text);
            }
        }
        let cleaned = out.trim().to_string();
        if cleaned.is_empty() {
            bail!("offline whisper-rs heard silence / no speech");
        }
        Ok(cleaned)
    })
    .await
    .context("offline whisper-rs worker panicked")?
}

#[cfg(not(feature = "offline-whisper"))]
pub async fn transcribe_offline_wav(
    _model_filename: &str,
    _wav_path: &Path,
    _language: Option<&str>,
) -> Result<String> {
    bail!(
        "This build was compiled without the `offline-whisper` feature. Rebuild with `--features offline-whisper` or use Whisper API / Local CLI."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_stereo_48k_wav_to_16k_mono_f32() {
        let dir = tempfile::tempdir().unwrap();
        let wav_path = dir.path().join("tone.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 48_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(&wav_path, spec).unwrap();
        // 0.1 seconds @ 48kHz stereo = 4800 frames
        for i in 0..4800 {
            let v = ((i as f32 * 0.05).sin() * 16000.0) as i16;
            writer.write_sample(v).unwrap();
            writer.write_sample(v).unwrap();
        }
        writer.finalize().unwrap();

        let pcm = decode_wav_to_16k_mono_f32(&wav_path).unwrap();
        // 0.1 seconds @ 16kHz = 1600 samples
        assert!((pcm.len() as i32 - 1600).abs() <= 2);
        assert!(pcm.iter().all(|s| (-1.0..=1.0).contains(s)));
    }

    #[test]
    fn catalog_contains_default_base_model() {
        assert!(find_model_spec("ggml-base.bin").is_some());
        assert!(find_model_spec("tiny").is_some());
    }
}
