pub mod capture;
pub mod chunking;
pub mod feedback;
pub mod vad;

use capture::{AudioCapture, CaptureMode, CaptureResult};
use feedback::OutputMuteGuard;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::AppHandle;
use vad::{VadEngine, VadOutput};

pub use capture::list_audio_devices;
pub use chunking::{join_transcripts, split_long_audio};
pub use feedback::{play_chime, play_wav_file};

pub struct AudioManager {
    capture: AudioCapture,
    vad: VadEngine,
    mute_guard: Arc<Mutex<Option<OutputMuteGuard>>>,
    mute_gen: Arc<AtomicU64>,
    bundled_vad_path: Mutex<Option<PathBuf>>,
}

impl AudioManager {
    pub fn new() -> Self {
        Self {
            capture: AudioCapture::new(),
            vad: VadEngine::new(),
            mute_guard: Arc::new(Mutex::new(None)),
            mute_gen: Arc::new(AtomicU64::new(0)),
            bundled_vad_path: Mutex::new(None),
        }
    }

    pub fn set_bundled_vad_path(&self, path: PathBuf) {
        if let Ok(mut guard) = self.bundled_vad_path.lock() {
            *guard = Some(path);
        }
    }

    pub fn has_bundled_vad(&self) -> bool {
        self.bundled_vad_path
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|p| p.is_file()))
            .unwrap_or(false)
    }

    pub fn is_recording(&self) -> bool {
        self.capture.is_recording()
    }

    pub fn start_recording(
        &self,
        app: AppHandle,
        preferred_device: Option<String>,
        audio_feedback_enabled: bool,
        audio_feedback_volume: f32,
        mute_while_recording: bool,
        live_pcm_tx: Option<std::sync::mpsc::SyncSender<Vec<f32>>>,
    ) -> Result<(), String> {
        self.capture.set_chime_gate(audio_feedback_enabled);
        if let Err(err) = self
            .capture
            .start(app, preferred_device, CaptureMode::OnDemand, live_pcm_tx)
        {
            self.capture.set_chime_gate(false);
            return Err(err);
        }

        let gen = self.mute_gen.fetch_add(1, Ordering::SeqCst) + 1;
        if audio_feedback_enabled || mute_while_recording {
            let guard_arc = Arc::clone(&self.mute_guard);
            let gen_arc = Arc::clone(&self.mute_gen);
            let chime_gate = self.capture.chime_gate_handle();
            let _ = std::thread::Builder::new()
                .name("voca-chime-mute".to_string())
                .spawn(move || {
                    if audio_feedback_enabled {
                        feedback::play_chime_blocking("start", audio_feedback_volume);
                    }
                    if mute_while_recording && gen_arc.load(Ordering::SeqCst) == gen {
                        if let Ok(mut guard) = guard_arc.lock() {
                            if gen_arc.load(Ordering::SeqCst) == gen && guard.is_none() {
                                *guard = OutputMuteGuard::engage();
                            }
                        }
                    }
                    if audio_feedback_enabled {
                        std::thread::sleep(std::time::Duration::from_millis(140));
                        if gen_arc.load(Ordering::SeqCst) == gen {
                            chime_gate.store(false, Ordering::Release);
                        }
                    }
                });
        }

        Ok(())
    }

    pub fn finish_recording(
        &self,
        cancelled: bool,
        audio_feedback_enabled: bool,
        audio_feedback_volume: f32,
    ) -> Result<CaptureResult, String> {
        let result = self.capture.stop(cancelled);
        self.capture.set_chime_gate(false);
        self.release_mute_guard();
        if !cancelled && audio_feedback_enabled {
            feedback::play_chime("stop", audio_feedback_volume);
        }
        result
    }

    pub fn release_mute_guard(&self) {
        self.mute_gen.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut guard) = self.mute_guard.lock() {
            *guard = None;
        }
    }

    pub fn release_idle_mic(&self) {
        self.capture.release_if_idle();
    }

    pub fn filter_speech(
        &self,
        samples_16k: &[f32],
        downloaded_vad_path: &Path,
        threshold: f32,
        streaming_mode: bool,
    ) -> VadOutput {
        let bundled = self.bundled_vad_path.lock().ok().and_then(|g| g.clone());
        let mut candidates: Vec<&Path> = Vec::new();
        if let Some(ref b) = bundled {
            if b.is_file() {
                candidates.push(b.as_path());
            }
        }
        candidates.push(downloaded_vad_path);
        self.vad
            .analyze_and_filter(samples_16k, &candidates, threshold, streaming_mode)
    }
}

pub fn save_wav_16k(path: &Path, samples: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec).map_err(|e| e.to_string())?;
    for &s in samples {
        let clamped = (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        writer.write_sample(clamped).map_err(|e| e.to_string())?;
    }
    writer.finalize().map_err(|e| e.to_string())
}

pub fn load_wav_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let raw: Vec<f32> = match spec.sample_format {
        SampleFormat::Int => reader
            .samples::<i16>()
            .filter_map(Result::ok)
            .map(|s| s as f32 / i16::MAX as f32)
            .collect(),
        SampleFormat::Float => reader.samples::<f32>().filter_map(Result::ok).collect(),
    };
    let mono = if spec.channels > 1 {
        let ch = spec.channels as usize;
        raw.chunks(ch)
            .map(|f| f.iter().sum::<f32>() / ch as f32)
            .collect()
    } else {
        raw
    };
    Ok(capture::resample_to_16k(&mono, spec.sample_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_round_trip_preserves_samples_and_length() {
        let dir = std::env::temp_dir().join(format!("voca-wav-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip.wav");
        let input: Vec<f32> = (0..1600)
            .map(|i| (i as f32 * 0.05).sin() * 0.5)
            .collect();

        save_wav_16k(&path, &input).unwrap();
        let decoded = load_wav_16k(&path).unwrap();
        assert_eq!(decoded.len(), input.len());
        let max_err = input
            .iter()
            .zip(decoded.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_err < 0.001);

        let _ = fs::remove_dir_all(&dir);
    }
}
