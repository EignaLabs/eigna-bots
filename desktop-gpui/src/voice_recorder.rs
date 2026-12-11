//! Cross-OS in-memory microphone capture (`cpal`) encoded as 16 kHz mono 16-bit PCM RIFF WAV.
//!
//! Runs the platform audio input stream (`CoreAudio` on macOS, `WASAPI` on Windows, `ALSA` on
//! Linux) on a dedicated capture thread so [`VoiceRecorder`] stays `Send` and never blocks the
//! GPUI main thread.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
pub const TARGET_CHANNELS: u16 = 1;
pub const MIN_RECORDED_SAMPLES: usize = 1_600; // 100 ms at 16 kHz
pub const MAX_RECORDING_DURATION: Duration = Duration::from_secs(120);
pub const MAX_RECORDED_SAMPLES: usize = (TARGET_SAMPLE_RATE as usize) * 120;

/// Encodes mono or multi-channel 16-bit signed PCM samples into a valid RIFF WAVE buffer.
pub fn encode_pcm16_wav(samples: &[i16], sample_rate: u32, channels: u16) -> Vec<u8> {
    let ch = channels.max(1);
    let sr = sample_rate.max(1);
    let bits_per_sample: u16 = 16;
    let byte_rate: u32 = sr
        .saturating_mul(u32::from(ch))
        .saturating_mul(u32::from(bits_per_sample) / 8);
    let block_align: u16 = ch.saturating_mul(bits_per_sample / 8);
    let data_bytes: u32 = (samples.len().saturating_mul(2)).min(u32::MAX as usize) as u32;
    let riff_chunk_size: u32 = 36u32.saturating_add(data_bytes);

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_chunk_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM format tag
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Validates that a byte slice has a minimal RIFF WAVE header (`>= 44` bytes, `RIFF....WAVE`).
pub fn validate_wav_header(wav_bytes: &[u8]) -> Result<(), String> {
    if wav_bytes.len() < 44 {
        return Err("Audio clip is too short to be a valid WAV file.".into());
    }
    if &wav_bytes[0..4] != b"RIFF" || &wav_bytes[8..12] != b"WAVE" {
        return Err("Invalid WAV header (expected RIFF/WAVE).".into());
    }
    Ok(())
}

/// Downmixes interleaved `f32` frames (`[-1.0, 1.0]`) to mono and linearly resamples from
/// `in_rate` to `out_rate`, returning 16-bit PCM samples.
pub fn downmix_and_resample_to_mono_i16(
    interleaved: &[f32],
    channels: usize,
    in_rate: u32,
    out_rate: u32,
) -> Vec<i16> {
    let ch = channels.max(1);
    let frame_count = interleaved.len() / ch;
    if frame_count == 0 || in_rate == 0 || out_rate == 0 {
        return Vec::new();
    }

    let mut mono = Vec::with_capacity(frame_count);
    let inv_ch = 1.0_f32 / (ch as f32);
    for frame in interleaved.chunks_exact(ch) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push((sum * inv_ch).clamp(-1.0, 1.0));
    }

    if in_rate == out_rate {
        return mono
            .into_iter()
            .map(|s| (s * i16::MAX as f32).round() as i16)
            .collect();
    }

    let ratio = (in_rate as f64) / (out_rate as f64);
    let out_len = (((frame_count as f64) / ratio).floor() as usize).max(1);
    let mut out = Vec::with_capacity(out_len);
    for idx in 0..out_len {
        let src_pos = (idx as f64) * ratio;
        let i0 = (src_pos.floor() as usize).min(frame_count - 1);
        let i1 = (i0 + 1).min(frame_count - 1);
        let frac = (src_pos - (i0 as f64)) as f32;
        let sample = mono[i0] + (mono[i1] - mono[i0]) * frac;
        out.push((sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16);
    }
    out
}

struct ActiveRecording {
    stop_tx: mpsc::Sender<()>,
    join: JoinHandle<Result<Vec<u8>, String>>,
}

/// Non-blocking microphone recorder producing 16 kHz mono 16-bit PCM WAV bytes.
#[derive(Default)]
pub struct VoiceRecorder {
    active: Option<ActiveRecording>,
}

impl VoiceRecorder {
    pub fn new() -> Self {
        Self { active: None }
    }

    pub fn is_recording(&self) -> bool {
        self.active.is_some()
    }

    /// Starts capturing from the OS default input device. Returns an error immediately if no
    /// microphone is available or if OS microphone permission is denied.
    pub fn start(&mut self) -> Result<(), String> {
        self.cancel();

        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), String>>(1);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let join = thread::Builder::new()
            .name("eigna-voice-recorder".into())
            .spawn(move || run_capture_thread(ready_tx, stop_rx))
            .map_err(|e| format!("Could not start microphone capture thread: {e}"))?;

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {
                self.active = Some(ActiveRecording { stop_tx, join });
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = join.join();
                Err(err)
            }
            Err(_) => {
                let _ = stop_tx.send(());
                let _ = join.join();
                Err(
                    "Timed out opening microphone. Check Microphone permission in OS settings."
                        .into(),
                )
            }
        }
    }

    /// Stops recording and returns the encoded 16 kHz mono WAV buffer.
    pub fn stop(&mut self) -> Result<Vec<u8>, String> {
        let Some(active) = self.active.take() else {
            return Err("Microphone is not recording.".into());
        };
        let _ = active.stop_tx.send(());
        match active.join.join() {
            Ok(res) => res,
            Err(_) => Err("Microphone capture thread exited unexpectedly.".into()),
        }
    }

    /// Stops any active recording and discards captured audio.
    pub fn cancel(&mut self) {
        if let Some(active) = self.active.take() {
            let _ = active.stop_tx.send(());
            let _ = active.join.join();
        }
    }
}

impl Drop for VoiceRecorder {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn push_capped_samples(buf: &Arc<Mutex<Vec<i16>>>, chunk: &[i16]) {
    if chunk.is_empty() {
        return;
    }
    if let Ok(mut guard) = buf.lock() {
        let remaining = MAX_RECORDED_SAMPLES.saturating_sub(guard.len());
        if remaining > 0 {
            let take = chunk.len().min(remaining);
            guard.extend_from_slice(&chunk[..take]);
        }
    }
}

fn run_capture_thread(
    ready_tx: mpsc::SyncSender<Result<(), String>>,
    stop_rx: mpsc::Receiver<()>,
) -> Result<Vec<u8>, String> {
    let host = cpal::default_host();
    let Some(device) = host.default_input_device() else {
        let msg =
            "No microphone input device detected. Connect a microphone and try again.".to_string();
        let _ = ready_tx.send(Err(msg.clone()));
        return Err(msg);
    };

    let config = match device.default_input_config() {
        Ok(cfg) => cfg,
        Err(err) => {
            let msg = format!(
                "Could not access microphone ({err}). Grant Microphone permission in System Settings."
            );
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let channels = usize::from(config.channels().max(1));
    let in_rate = config.sample_rate().0.max(1);
    let sample_format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();
    let samples: Arc<Mutex<Vec<i16>>> = Arc::new(Mutex::new(Vec::with_capacity(16_000 * 4)));
    let stream_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let err_slot = Arc::clone(&stream_err);
    let err_fn = move |err: cpal::StreamError| {
        if let Ok(mut guard) = err_slot.lock() {
            if guard.is_none() {
                *guard = Some(format!("Microphone stream error: {err}"));
            }
        }
    };

    let stream_result = match sample_format {
        cpal::SampleFormat::F32 => {
            let buf = Arc::clone(&samples);
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let pcm = downmix_and_resample_to_mono_i16(
                        data,
                        channels,
                        in_rate,
                        TARGET_SAMPLE_RATE,
                    );
                    push_capped_samples(&buf, &pcm);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::I16 => {
            let buf = Arc::clone(&samples);
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    let f32_buf: Vec<f32> = data
                        .iter()
                        .map(|&s| (f32::from(s)) / (f32::from(i16::MAX)))
                        .collect();
                    let pcm = downmix_and_resample_to_mono_i16(
                        &f32_buf,
                        channels,
                        in_rate,
                        TARGET_SAMPLE_RATE,
                    );
                    push_capped_samples(&buf, &pcm);
                },
                err_fn,
                None,
            )
        }
        cpal::SampleFormat::U16 => {
            let buf = Arc::clone(&samples);
            device.build_input_stream(
                &stream_config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| {
                    let f32_buf: Vec<f32> = data
                        .iter()
                        .map(|&s| ((f32::from(s)) - 32768.0) / 32768.0)
                        .collect();
                    let pcm = downmix_and_resample_to_mono_i16(
                        &f32_buf,
                        channels,
                        in_rate,
                        TARGET_SAMPLE_RATE,
                    );
                    push_capped_samples(&buf, &pcm);
                },
                err_fn,
                None,
            )
        }
        other => {
            let msg = format!("Unsupported microphone sample format: {other:?}");
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let stream = match stream_result {
        Ok(s) => s,
        Err(err) => {
            let msg = format!(
                "Could not open microphone stream ({err}). Check OS Microphone permissions."
            );
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    if let Err(err) = stream.play() {
        let msg =
            format!("Could not start microphone capture ({err}). Check OS Microphone permissions.");
        let _ = ready_tx.send(Err(msg.clone()));
        return Err(msg);
    }

    let _ = ready_tx.send(Ok(()));
    let _ = stop_rx.recv_timeout(MAX_RECORDING_DURATION);
    drop(stream);

    let captured = samples.lock().map(|g| g.clone()).unwrap_or_default();
    if captured.len() < MIN_RECORDED_SAMPLES {
        if let Ok(guard) = stream_err.lock() {
            if let Some(err) = guard.as_ref() {
                return Err(err.clone());
            }
        }
        return Err(
            "No speech captured. Check Microphone permission in System Settings and speak clearly."
                .into(),
        );
    }

    Ok(encode_pcm16_wav(
        &captured,
        TARGET_SAMPLE_RATE,
        TARGET_CHANNELS,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_pcm16_wav_writes_valid_riff_wave_header_and_payload() {
        let samples: Vec<i16> = vec![0, 1000, -1000, 32767, -32768];
        let wav = encode_pcm16_wav(&samples, 16_000, 1);
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()),
            36 + (samples.len() as u32) * 2
        );
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()), 1); // PCM
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1); // mono
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32_000); // byte rate
        assert_eq!(u16::from_le_bytes(wav[32..34].try_into().unwrap()), 2); // block align
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16); // bits
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(
            u32::from_le_bytes(wav[40..44].try_into().unwrap()),
            (samples.len() as u32) * 2
        );
        assert!(validate_wav_header(&wav).is_ok());
    }

    #[test]
    fn validate_wav_header_rejects_short_or_non_riff_bytes() {
        assert!(validate_wav_header(&[]).is_err());
        assert!(validate_wav_header(&[0u8; 43]).is_err());
        assert!(validate_wav_header(&[0u8; 64]).is_err());
        let mut bad = [0u8; 44];
        bad[0..4].copy_from_slice(b"RIFF");
        bad[8..12].copy_from_slice(b"AVI ");
        assert!(validate_wav_header(&bad).is_err());
    }

    #[test]
    fn downmix_and_resample_converts_stereo_48k_to_mono_16k() {
        // 48 frames of stereo 48 kHz -> 16 frames of mono 16 kHz.
        let mut stereo = Vec::with_capacity(48 * 2);
        for _ in 0..48 {
            stereo.push(0.5);
            stereo.push(0.5);
        }
        let pcm = downmix_and_resample_to_mono_i16(&stereo, 2, 48_000, 16_000);
        assert_eq!(pcm.len(), 16);
        assert!(pcm.iter().all(|&s| (s - 16384).abs() <= 2));
    }

    #[test]
    fn recorder_stop_when_idle_returns_clear_error() {
        let mut rec = VoiceRecorder::new();
        assert!(!rec.is_recording());
        assert!(rec.stop().is_err());
    }
}
