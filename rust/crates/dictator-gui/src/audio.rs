use anyhow::{anyhow, Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const RING_SAMPLES: usize = 32;

/// Live cross-platform audio recorder backed by `cpal` (ALSA/PulseAudio/PipeWire on Linux,
/// WASAPI on Windows). Captures PCM samples and maintains a live RMS waveform ringbuffer
/// for the `DotScope` visualizer.
pub struct AudioRecorder {
    stream: cpal::Stream,
    samples: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
    channels: u16,
    rms_ring: Arc<Mutex<Vec<f32>>>,
    started_at: Instant,
}

impl AudioRecorder {
    pub fn list_input_devices() -> Vec<String> {
        let mut names = vec!["System Default".to_string()];
        let host = cpal::default_host();
        if let Ok(devices) = host.input_devices() {
            for dev in devices {
                if let Ok(name) = dev.name() {
                    if !name.trim().is_empty() && !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
        names
    }

    pub fn start(preferred_device: Option<&str>) -> Result<Self> {
        let host = cpal::default_host();
        let device = if let Some(pref) =
            preferred_device.filter(|d| !d.is_empty() && *d != "System Default")
        {
            host.input_devices()
                .ok()
                .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(pref)))
                .or_else(|| host.default_input_device())
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| anyhow!("no audio input device (microphone) found"))?;

        let supported = device
            .default_input_config()
            .context("failed to query default microphone configuration")?;
        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels();
        let samples = Arc::new(Mutex::new(Vec::<f32>::with_capacity(
            sample_rate as usize * 10,
        )));
        let rms_ring = Arc::new(Mutex::new(vec![0.0_f32; RING_SAMPLES]));

        let samples_cb = samples.clone();
        let rms_cb = rms_ring.clone();
        let err_fn = |err| {
            tracing::warn!("microphone stream error: {err}");
        };

        let config: cpal::StreamConfig = supported.clone().into();
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| push_samples(data, channels, &samples_cb, &rms_cb),
                err_fn,
                None,
            )?,
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let floats: Vec<f32> =
                        data.iter().map(|s| *s as f32 / i16::MAX as f32).collect();
                    push_samples(&floats, channels, &samples_cb, &rms_cb);
                },
                err_fn,
                None,
            )?,
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config,
                move |data: &[u16], _| {
                    let floats: Vec<f32> = data
                        .iter()
                        .map(|s| (*s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                        .collect();
                    push_samples(&floats, channels, &samples_cb, &rms_cb);
                },
                err_fn,
                None,
            )?,
            other => return Err(anyhow!("unsupported microphone sample format: {other:?}")),
        };

        stream
            .play()
            .context("failed to start microphone capture")?;

        Ok(Self {
            stream,
            samples,
            sample_rate,
            channels,
            rms_ring,
            started_at: Instant::now(),
        })
    }

    pub fn waveform_levels(&self) -> Vec<f32> {
        self.rms_ring
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn elapsed_ms(&self) -> u64 {
        self.started_at.elapsed().as_millis() as u64
    }

    /// Stops recording and writes a mono 16-bit PCM WAV file ready for Whisper / local STT.
    pub fn stop_and_write_wav(self, output_path: &Path) -> Result<u64> {
        let elapsed = self.elapsed_ms();
        drop(self.stream);
        let captured = self
            .samples
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        if captured.is_empty() {
            return Err(anyhow!("no audio samples were captured"));
        }
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: self.sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = hound::WavWriter::create(output_path, spec)
            .with_context(|| format!("failed to create WAV file {}", output_path.display()))?;
        let stride = self.channels.max(1) as usize;
        for frame in captured.chunks(stride) {
            let mono = frame.iter().copied().sum::<f32>() / frame.len() as f32;
            let sample = (mono.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            writer.write_sample(sample)?;
        }
        writer.finalize()?;
        Ok(elapsed)
    }
}

fn push_samples(
    data: &[f32],
    channels: u16,
    samples: &Arc<Mutex<Vec<f32>>>,
    rms_ring: &Arc<Mutex<Vec<f32>>>,
) {
    if data.is_empty() {
        return;
    }
    if let Ok(mut buf) = samples.lock() {
        // Keep recording capped at ~5 minutes to bound memory
        if buf.len() < 48_000 * 300 * channels.max(1) as usize {
            buf.extend_from_slice(data);
        }
    }
    let sum_sq: f32 = data.iter().map(|s| s * s).sum();
    let rms = (sum_sq / data.len() as f32).sqrt();
    if let Ok(mut ring) = rms_ring.lock() {
        if ring.len() >= RING_SAMPLES {
            ring.remove(0);
        }
        ring.push(rms);
    }
}
