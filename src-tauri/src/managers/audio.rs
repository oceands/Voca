use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use tauri::AppHandle;

use crate::audio::{
    play_chime, play_chime_blocking, AudioCapture, CaptureMode, CaptureResult, OutputMuteGuard,
    VadEngine, VadOutput,
};

pub struct AudioManager {
    capture: AudioCapture,
    vad: VadEngine,
    mute_guard: Arc<Mutex<Option<OutputMuteGuard>>>,
    mute_gen: Arc<AtomicU64>,
    bundled_vad_path: Mutex<Option<PathBuf>>,
}

impl Default for AudioManager {
    fn default() -> Self {
        Self::new()
    }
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
        let mut guard = self
            .bundled_vad_path
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Some(path);
    }

    pub fn has_bundled_vad(&self) -> bool {
        self.bundled_vad_path
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|p| p.is_file())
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
        if let Err(err) =
            self.capture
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
                        play_chime_blocking("start", audio_feedback_volume);
                    }
                    if mute_while_recording && gen_arc.load(Ordering::SeqCst) == gen {
                        let mut guard = guard_arc.lock().unwrap_or_else(PoisonError::into_inner);
                        if gen_arc.load(Ordering::SeqCst) == gen && guard.is_none() {
                            *guard = OutputMuteGuard::engage();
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
            play_chime("stop", audio_feedback_volume);
        }
        result
    }

    pub fn release_mute_guard(&self) {
        self.mute_gen.fetch_add(1, Ordering::SeqCst);
        let mut guard = self
            .mute_guard
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = None;
    }

    pub fn release_idle_mic(&self) {
        self.capture.release_if_idle();
    }

    pub fn start_mic_monitor(
        &self,
        app: AppHandle,
        preferred_device: Option<String>,
    ) -> Result<(), String> {
        self.stop_mic_monitor();
        self.capture.set_chime_gate(false);
        self.capture
            .start(app, preferred_device, CaptureMode::OnDemand, None)
    }

    pub fn stop_mic_monitor(&self) {
        if self.capture.is_recording() {
            let _ = self.capture.stop(true);
        }
        self.capture.set_chime_gate(false);
    }

    pub fn filter_speech(
        &self,
        samples_16k: &[f32],
        downloaded_vad_path: &Path,
        threshold: f32,
        streaming_mode: bool,
    ) -> VadOutput {
        let bundled = self
            .bundled_vad_path
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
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
