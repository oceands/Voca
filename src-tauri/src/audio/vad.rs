use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use transcribe_cpp::{
    init_backends_with, Backend, BackendMask, Model, ModelOptions, VadOptions, VadSession,
};

pub const FRAME_SIZE: usize = 512; // 32 ms @ 16 kHz
pub const PRE_ROLL_FRAMES: usize = 14; // ~448 ms
pub const ONSET_FRAMES: usize = 2; // ~64 ms speech onset confirmation
pub const HANGOVER_FRAMES_BATCH: usize = 14; // ~448 ms
pub const HANGOVER_FRAMES_STREAM: usize = 52; // ~1664 ms

static CPU_BACKEND_INIT: Once = Once::new();

#[derive(Debug, Clone)]
pub struct VadOutput {
    pub speech_samples: Vec<f32>,
    pub frame_probs: Vec<f32>,
}

struct CachedVadSession {
    model_path: PathBuf,
    session: VadSession,
}

pub struct VadEngine {
    cached: Mutex<Option<CachedVadSession>>,
}

impl VadEngine {
    pub fn new() -> Self {
        Self {
            cached: Mutex::new(None),
        }
    }

    /// Computes speech probabilities using a cached Silero VAD session via `transcribe-cpp`
    /// on CPU and applies `SmoothedVad` gating. Falls back cleanly to RMS energy gating if no
    /// Silero GGUF model exists on disk.
    pub fn analyze_and_filter(
        &self,
        samples_16k: &[f32],
        candidate_paths: &[&Path],
        threshold: f32,
        streaming_mode: bool,
    ) -> VadOutput {
        if samples_16k.len() < FRAME_SIZE {
            return VadOutput {
                speech_samples: samples_16k.to_vec(),
                frame_probs: Vec::new(),
            };
        }

        let resolved = candidate_paths.iter().copied().find(|p| p.is_file());
        if let Some(model_path) = resolved {
            match self.infer_silero_probs(samples_16k, model_path) {
                Ok(probs) if !probs.is_empty() => {
                    return filter_by_mask(samples_16k, &probs, threshold, streaming_mode);
                }
                Ok(_) => {
                    log::warn!("Silero VAD returned zero frames; falling back to RMS gate");
                }
                Err(err) => {
                    log::warn!("Silero VAD inference failed ({err}); falling back to RMS gate");
                }
            }
        }

        let probs = compute_rms_probs(samples_16k, threshold);
        filter_by_mask(samples_16k, &probs, threshold, streaming_mode)
    }

    fn infer_silero_probs(
        &self,
        samples_16k: &[f32],
        model_path: &Path,
    ) -> Result<Vec<f32>, String> {
        CPU_BACKEND_INIT.call_once(|| {
            let _ = init_backends_with(None::<&Path>, BackendMask::for_backend(Backend::Cpu));
        });

        let mut guard = self.cached.lock().map_err(|e| e.to_string())?;
        let needs_load = guard
            .as_ref()
            .map(|c| c.model_path != model_path)
            .unwrap_or(true);

        if needs_load {
            let opts = ModelOptions {
                backend: Backend::Cpu,
                device: None,
                no_mmap: false,
                metadata_only: false,
            };
            let model = Model::load_with(model_path, &opts)
                .map_err(|e| format!("Failed to load Silero VAD GGUF: {e}"))?;
            let session = model
                .vad_session()
                .map_err(|e| format!("Failed to create Silero VAD session: {e}"))?;
            *guard = Some(CachedVadSession {
                model_path: model_path.to_path_buf(),
                session,
            });
        }

        let session = &mut guard.as_mut().ok_or("VAD session missing")?.session;
        let res = session
            .run(samples_16k, &VadOptions::default())
            .map_err(|e| format!("Silero VAD run failed: {e}"))?;

        let max_prob = res.probs.iter().copied().fold(0.0_f32, f32::max);
        log::info!(
            "Silero VAD ({}): frames={}, max_prob={:.3}",
            model_path.display(),
            res.probs.len(),
            max_prob
        );

        Ok(res.probs)
    }
}

/// Smoothed VAD hysteresis gate with pre-roll ring buffer, speech onset confirmation,
/// and configurable batch vs. streaming hangover tail.
pub struct SmoothedVad;

impl SmoothedVad {
    pub fn process_probabilities(probs: &[f32], threshold: f32, streaming_mode: bool) -> Vec<bool> {
        let n = probs.len();
        if n == 0 {
            return Vec::new();
        }

        let hangover_limit = if streaming_mode {
            HANGOVER_FRAMES_STREAM
        } else {
            HANGOVER_FRAMES_BATCH
        };

        let mut keep = vec![false; n];
        let mut active = false;
        let mut onset_streak = 0usize;
        let mut hangover_left = 0usize;

        for (idx, &prob) in probs.iter().enumerate() {
            let is_voiced = prob >= threshold;
            if is_voiced {
                onset_streak += 1;
                if !active && onset_streak >= ONSET_FRAMES {
                    active = true;
                    let onset_start = idx.saturating_sub(onset_streak - 1);
                    let pre_roll_start = onset_start.saturating_sub(PRE_ROLL_FRAMES);
                    for slot in &mut keep[pre_roll_start..=idx] {
                        *slot = true;
                    }
                    hangover_left = hangover_limit;
                } else if active {
                    keep[idx] = true;
                    hangover_left = hangover_limit;
                }
            } else {
                onset_streak = 0;
                if active {
                    if hangover_left > 0 {
                        keep[idx] = true;
                        hangover_left -= 1;
                    } else {
                        active = false;
                    }
                }
            }
        }

        keep
    }
}

fn compute_rms_probs(samples_16k: &[f32], threshold: f32) -> Vec<f32> {
    let num_frames = samples_16k.len() / FRAME_SIZE;
    let rms_cutoff = (threshold * 0.012).max(0.0025);
    (0..num_frames)
        .map(|idx| {
            let start = idx * FRAME_SIZE;
            let frame = &samples_16k[start..start + FRAME_SIZE];
            let rms = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME_SIZE as f32).sqrt();
            if rms >= rms_cutoff {
                (threshold + 0.25).min(0.99)
            } else {
                0.05
            }
        })
        .collect()
}

pub fn filter_by_mask(
    samples_16k: &[f32],
    probs: &[f32],
    threshold: f32,
    streaming_mode: bool,
) -> VadOutput {
    let available_frames = (samples_16k.len() / FRAME_SIZE).min(probs.len());
    let usable_probs = &probs[..available_frames];
    let keep = SmoothedVad::process_probabilities(usable_probs, threshold, streaming_mode);
    let speech_samples = collect_masked_frames(samples_16k, &keep);
    let filtered_probs: Vec<f32> = usable_probs
        .iter()
        .zip(keep.iter())
        .filter_map(|(&p, &k)| k.then_some(p))
        .collect();
    VadOutput {
        speech_samples,
        frame_probs: filtered_probs,
    }
}

pub fn collect_masked_frames(samples_16k: &[f32], keep: &[bool]) -> Vec<f32> {
    let mut out = Vec::with_capacity(samples_16k.len());
    for (idx, &k) in keep.iter().enumerate() {
        if k {
            let start = idx * FRAME_SIZE;
            if start + FRAME_SIZE <= samples_16k.len() {
                out.extend_from_slice(&samples_16k[start..start + FRAME_SIZE]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothed_vad_requires_onset_and_applies_preroll_and_hangover() {
        let mut probs = vec![0.1_f32; 50];
        probs[2] = 0.9;
        for slot in &mut probs[20..25] {
            *slot = 0.92;
        }

        let keep = SmoothedVad::process_probabilities(&probs, 0.45, false);
        assert!(!keep[2]);
        assert!(!keep[5]);
        assert!(keep[6]);
        assert!(keep[20]);
        assert!(keep[38]);
        assert!(!keep[39]);
    }

    #[test]
    fn smoothed_vad_streaming_uses_longer_hangover() {
        let mut probs = vec![0.1_f32; 90];
        probs[10] = 0.95;
        probs[11] = 0.95;

        let batch = SmoothedVad::process_probabilities(&probs, 0.45, false);
        let stream = SmoothedVad::process_probabilities(&probs, 0.45, true);
        let batch_count = batch.iter().filter(|&&b| b).count();
        let stream_count = stream.iter().filter(|&&b| b).count();
        assert!(stream_count > batch_count);
    }

    #[test]
    fn filtered_frame_probs_align_one_to_one_with_speech_samples() {
        let num_frames = 60;
        let samples = vec![0.1_f32; num_frames * FRAME_SIZE];
        let mut probs = vec![0.05_f32; num_frames];
        for p in &mut probs[25..35] {
            *p = 0.92;
        }
        let out = filter_by_mask(&samples, &probs, 0.45, false);
        assert_eq!(out.frame_probs.len() * FRAME_SIZE, out.speech_samples.len());
        assert!(out.frame_probs.len() < num_frames);
    }

    #[test]
    fn bundled_silero_vad_gguf_runs_inference_cleanly() {
        let vad_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/models/silero-vad-v6.2-F32.gguf");
        assert!(
            vad_path.is_file(),
            "bundled silero-vad-v6.2-F32.gguf must exist"
        );

        let num_frames = 20;
        let samples = vec![0.0_f32; num_frames * FRAME_SIZE];
        let engine = VadEngine::new();
        let probs = engine
            .infer_silero_probs(&samples, &vad_path)
            .expect("Silero VAD GGUF inference should succeed on CPU");
        assert_eq!(probs.len(), num_frames);
        assert!(probs
            .iter()
            .all(|p| p.is_finite() && *p >= 0.0 && *p <= 1.0));
    }
}
