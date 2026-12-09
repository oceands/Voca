use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};
use rubato::audioadapter_buffers::direct::{InterleavedSlice, SequentialSliceOfVecs};
use rubato::{
    Async, Fft, FixedAsync, FixedSync, Resampler, SincInterpolationParameters,
    SincInterpolationType, WindowFunction,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::AppHandle;
use tauri_specta::Event;

use crate::events::AudioLevelsEvent;

const TARGET_SAMPLE_RATE: u32 = 16_000;
const LAZY_CLOSE_IDLE_SECS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum CaptureMode {
    OnDemand,
    AlwaysOn,
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub samples_16k: Vec<f32>,
    pub duration_sec: f64,
    pub input_silent: bool,
}

pub fn list_audio_devices() -> Vec<String> {
    let mut names = vec!["System Default Microphone".to_string()];
    let host = cpal::default_host();
    if let Ok(devices) = host.input_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

enum CaptureControl {
    StartClip {
        app: AppHandle,
        ready_tx: mpsc::Sender<()>,
        live_pcm_tx: Option<mpsc::SyncSender<Vec<f32>>>,
    },
    FinishClip {
        cancelled: bool,
        reply_tx: mpsc::Sender<CaptureResult>,
    },
    Shutdown,
}

struct WarmCaptureSession {
    device_label: String,
    mode: CaptureMode,
    is_recording: Arc<AtomicBool>,
    ctrl_tx: mpsc::Sender<CaptureControl>,
    join_handle: Option<JoinHandle<()>>,
    last_used: Instant,
}

pub struct AudioCapture {
    session: Mutex<Option<WarmCaptureSession>>,
    recording_flag: Arc<AtomicBool>,
    chime_gate: Arc<AtomicBool>,
}

impl AudioCapture {
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
            recording_flag: Arc::new(AtomicBool::new(false)),
            chime_gate: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_recording(&self) -> bool {
        self.recording_flag.load(Ordering::Relaxed)
    }

    pub fn set_chime_gate(&self, gated: bool) {
        self.chime_gate.store(gated, Ordering::Release);
    }

    pub fn chime_gate_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.chime_gate)
    }

    pub fn start(
        &self,
        app: AppHandle,
        preferred_device: Option<String>,
        mode: CaptureMode,
        live_pcm_tx: Option<mpsc::SyncSender<Vec<f32>>>,
    ) -> Result<(), String> {
        let label = preferred_device
            .as_deref()
            .filter(|d| !d.is_empty())
            .unwrap_or("System Default Microphone")
            .to_string();

        if self.is_recording() {
            return Ok(());
        }

        // Reuse warm stream if it matches the selected device
        let reused_ctrl = {
            let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
            let can_reuse = guard
                .as_ref()
                .map(|s| {
                    s.device_label == label
                        && s.join_handle
                            .as_ref()
                            .map(|h| !h.is_finished())
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            if can_reuse {
                let s = guard.as_mut().unwrap();
                s.mode = mode;
                s.last_used = Instant::now();
                Some(s.ctrl_tx.clone())
            } else {
                if let Some(mut old) = guard.take() {
                    let _ = old.ctrl_tx.send(CaptureControl::Shutdown);
                    if let Some(jh) = old.join_handle.take() {
                        let _ = jh.join();
                    }
                }
                None
            }
        };

        let (ready_tx, ready_rx) = mpsc::channel::<()>();
        let mut live_pcm_tx = live_pcm_tx;

        if let Some(ctrl_tx) = reused_ctrl {
            if ctrl_tx
                .send(CaptureControl::StartClip {
                    app: app.clone(),
                    ready_tx: ready_tx.clone(),
                    live_pcm_tx: live_pcm_tx.take(),
                })
                .is_ok()
                && ready_rx.recv_timeout(Duration::from_secs(2)).is_ok()
            {
                self.recording_flag.store(true, Ordering::Relaxed);
                return Ok(());
            }
            // Fall through to cold open if warm stream died
            let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(mut dead) = guard.take() {
                let _ = dead.ctrl_tx.send(CaptureControl::Shutdown);
                if let Some(jh) = dead.join_handle.take() {
                    let _ = jh.join();
                }
            }
        }

        // Open fresh warm capture stream
        let (ctrl_tx, ctrl_rx) = mpsc::channel::<CaptureControl>();
        let (init_tx, init_rx) = mpsc::channel::<Result<(), String>>();
        let is_rec = Arc::new(AtomicBool::new(true));
        let is_rec_worker = Arc::clone(&is_rec);
        let chime_gate_worker = Arc::clone(&self.chime_gate);
        let label_worker = label.clone();

        let join_handle = std::thread::Builder::new()
            .name("voca-audio-capture".to_string())
            .spawn(move || {
                run_capture_worker(
                    label_worker,
                    mode,
                    is_rec_worker,
                    chime_gate_worker,
                    ctrl_rx,
                    init_tx,
                    app,
                    ready_tx,
                    live_pcm_tx,
                );
            })
            .map_err(|e| format!("Failed to spawn audio thread: {e}"))?;

        match init_rx.recv_timeout(Duration::from_secs(4)) {
            Ok(Ok(())) => {
                let _ = ready_rx.recv_timeout(Duration::from_secs(2));
                self.recording_flag.store(true, Ordering::Relaxed);
                let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
                *guard = Some(WarmCaptureSession {
                    device_label: label,
                    mode,
                    is_recording: is_rec,
                    ctrl_tx,
                    join_handle: Some(join_handle),
                    last_used: Instant::now(),
                });
                Ok(())
            }
            Ok(Err(err)) => {
                let _ = ctrl_tx.send(CaptureControl::Shutdown);
                let _ = join_handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = ctrl_tx.send(CaptureControl::Shutdown);
                let _ = join_handle.join();
                Err("Timed out initializing microphone".to_string())
            }
        }
    }

    pub fn stop(&self, cancelled: bool) -> Result<CaptureResult, String> {
        self.recording_flag.store(false, Ordering::Relaxed);
        let ctrl_tx = {
            let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(sess) = guard.as_mut() else {
                return Ok(CaptureResult {
                    samples_16k: Vec::new(),
                    duration_sec: 0.0,
                    input_silent: false,
                });
            };
            sess.last_used = Instant::now();
            sess.is_recording.store(false, Ordering::Relaxed);
            sess.ctrl_tx.clone()
        };

        let (reply_tx, reply_rx) = mpsc::channel();
        if ctrl_tx
            .send(CaptureControl::FinishClip {
                cancelled,
                reply_tx,
            })
            .is_err()
        {
            return Ok(CaptureResult {
                samples_16k: Vec::new(),
                duration_sec: 0.0,
                input_silent: false,
            });
        }

        reply_rx
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "Timed out draining recorded audio".to_string())
    }

    pub fn release_if_idle(&self) {
        if self.is_recording() {
            return;
        }
        let mut guard = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let should_drop = guard
            .as_ref()
            .map(|s| {
                s.mode == CaptureMode::OnDemand
                    && !s.is_recording.load(Ordering::Relaxed)
                    && s.last_used.elapsed() >= Duration::from_secs(LAZY_CLOSE_IDLE_SECS)
            })
            .unwrap_or(false);

        if should_drop {
            if let Some(mut old) = guard.take() {
                let _ = old.ctrl_tx.send(CaptureControl::Shutdown);
                if let Some(jh) = old.join_handle.take() {
                    let _ = jh.join();
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_capture_worker(
    device_label: String,
    mode: CaptureMode,
    is_recording: Arc<AtomicBool>,
    chime_gate: Arc<AtomicBool>,
    ctrl_rx: mpsc::Receiver<CaptureControl>,
    init_tx: mpsc::Sender<Result<(), String>>,
    initial_app: AppHandle,
    initial_ready_tx: mpsc::Sender<()>,
    initial_live_tx: Option<mpsc::SyncSender<Vec<f32>>>,
) {
    let host = cpal::default_host();
    let device = if device_label != "System Default Microphone" {
        host.input_devices()
            .ok()
            .and_then(|mut devs| {
                devs.find(|d| d.name().map(|n| n == device_label).unwrap_or(false))
            })
            .or_else(|| host.default_input_device())
    } else {
        host.default_input_device()
    };

    let Some(device) = device else {
        let _ = init_tx.send(Err("No microphone input device found".to_string()));
        return;
    };

    let supported = match device.default_input_config() {
        Ok(cfg) => cfg,
        Err(e) => {
            let _ = init_tx.send(Err(format!("Failed to read mic config: {e}")));
            return;
        }
    };

    let sample_rate = supported.sample_rate().0;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();

    let samples: Arc<Mutex<Vec<f32>>> =
        Arc::new(Mutex::new(Vec::with_capacity(sample_rate as usize * 15)));
    let live_buf: Arc<Mutex<Vec<f32>>> =
        Arc::new(Mutex::new(Vec::with_capacity(sample_rate as usize)));
    let latest_levels: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(vec![0.14; 9]));
    let ready_slot: Arc<Mutex<Option<mpsc::Sender<()>>>> =
        Arc::new(Mutex::new(Some(initial_ready_tx)));
    let rec_flag_cb = Arc::clone(&is_recording);
    let chime_gate_cb = Arc::clone(&chime_gate);

    let samples_cb = Arc::clone(&samples);
    let live_cb = Arc::clone(&live_buf);
    let levels_cb = Arc::clone(&latest_levels);
    let ready_cb = Arc::clone(&ready_slot);

    let push_mono = move |mono_slice: &[f32]| {
        if !mono_slice.is_empty() {
            if let Ok(mut slot) = ready_cb.lock() {
                if let Some(tx) = slot.take() {
                    let _ = tx.send(());
                }
            }
        }
        if !rec_flag_cb.load(Ordering::Relaxed) || chime_gate_cb.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut buf) = samples_cb.lock() {
            buf.extend_from_slice(mono_slice);
        }
        if let Ok(mut lbuf) = live_cb.lock() {
            lbuf.extend_from_slice(mono_slice);
        }
        if mono_slice.is_empty() {
            return;
        }

        let mut bands = vec![0.14_f32; 9];
        let step = (mono_slice.len() / 9).max(1);
        for (b, slot) in bands.iter_mut().enumerate() {
            let start = (b * step).min(mono_slice.len() - 1);
            let end = ((b + 1) * step).min(mono_slice.len());
            let slice = &mono_slice[start..end];
            if !slice.is_empty() {
                let rms = (slice.iter().map(|s| s * s).sum::<f32>() / slice.len() as f32).sqrt();
                let env = 1.0 - ((b as f32 - 4.0).abs() * 0.08);
                *slot = (0.14 + (rms * 7.5 * env)).clamp(0.14, 1.0);
            }
        }
        if let Ok(mut lv) = levels_cb.lock() {
            *lv = bands;
        }
    };

    let stream_res = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            &config,
            move |data: &[f32], _| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|frame| frame.iter().sum::<f32>() / channels as f32)
                    .collect();
                push_mono(&mono);
            },
            |err| log::warn!("Voca audio stream error: {err}"),
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            &config,
            move |data: &[i16], _| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|frame| {
                        frame
                            .iter()
                            .map(|&s| s as f32 / i16::MAX as f32)
                            .sum::<f32>()
                            / channels as f32
                    })
                    .collect();
                push_mono(&mono);
            },
            |err| log::warn!("Voca audio stream error: {err}"),
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            &config,
            move |data: &[u16], _| {
                let mono: Vec<f32> = data
                    .chunks(channels)
                    .map(|frame| {
                        frame
                            .iter()
                            .map(|&s| (s as f32 / u16::MAX as f32) * 2.0 - 1.0)
                            .sum::<f32>()
                            / channels as f32
                    })
                    .collect();
                push_mono(&mono);
            },
            |err| log::warn!("Voca audio stream error: {err}"),
            None,
        ),
        other => {
            let _ = init_tx.send(Err(format!("Unsupported sample format: {other:?}")));
            return;
        }
    };

    let stream = match stream_res {
        Ok(s) => s,
        Err(e) => {
            let _ = init_tx.send(Err(format!("Failed to build input stream: {e}")));
            return;
        }
    };

    if let Err(e) = stream.play() {
        let _ = init_tx.send(Err(format!("Failed to start mic stream: {e}")));
        return;
    }

    let _ = init_tx.send(Ok(()));

    let mut current_app: Option<AppHandle> = Some(initial_app);
    let mut current_live_tx: Option<mpsc::SyncSender<Vec<f32>>> = initial_live_tx;
    let live_chunk_samples = ((sample_rate as usize) * 240 / 1000).max(512);
    let mut clip_started_at = Instant::now();
    let mut idle_since: Option<Instant> = None;

    loop {
        match ctrl_rx.recv_timeout(Duration::from_millis(33)) {
            Ok(CaptureControl::StartClip {
                app,
                ready_tx,
                live_pcm_tx,
            }) => {
                if let Ok(mut buf) = samples.lock() {
                    buf.clear();
                }
                if let Ok(mut lbuf) = live_buf.lock() {
                    lbuf.clear();
                }
                if let Ok(mut slot) = ready_slot.lock() {
                    *slot = Some(ready_tx);
                }
                current_app = Some(app);
                current_live_tx = live_pcm_tx;
                clip_started_at = Instant::now();
                idle_since = None;
                is_recording.store(true, Ordering::Relaxed);
                let _ = stream.play();
            }
            Ok(CaptureControl::FinishClip {
                cancelled,
                reply_tx,
            }) => {
                is_recording.store(false, Ordering::Relaxed);
                let duration_sec = clip_started_at.elapsed().as_secs_f64();
                let raw = samples
                    .lock()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                let live_tail = live_buf
                    .lock()
                    .map(|mut g| std::mem::take(&mut *g))
                    .unwrap_or_default();
                if let Some(tx) = current_live_tx.take() {
                    if !cancelled && !live_tail.is_empty() {
                        let tail_16k = resample_to_16k(&live_tail, sample_rate);
                        if !tail_16k.is_empty() {
                            let _ = tx.try_send(tail_16k);
                        }
                    }
                    drop(tx);
                }

                let result = if cancelled || raw.is_empty() {
                    CaptureResult {
                        samples_16k: Vec::new(),
                        duration_sec,
                        input_silent: false,
                    }
                } else {
                    let input_silent = raw.iter().all(|&s| s == 0.0);
                    let samples_16k = if input_silent {
                        Vec::new()
                    } else {
                        resample_to_16k(&raw, sample_rate)
                    };
                    CaptureResult {
                        samples_16k,
                        duration_sec,
                        input_silent,
                    }
                };

                let _ = reply_tx.send(result);
                current_app = None;
                idle_since = Some(Instant::now());
            }
            Ok(CaptureControl::Shutdown) => {
                drop(current_live_tx.take());
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if is_recording.load(Ordering::Relaxed) {
                    if let Some(app) = current_app.as_ref() {
                        let lv = latest_levels.lock().unwrap_or_else(PoisonError::into_inner);
                        let _ = AudioLevelsEvent(lv.clone()).emit(app);
                    }
                    if let Some(tx) = current_live_tx.as_ref() {
                        let chunk = live_buf.lock().ok().and_then(|mut g| {
                            if g.len() >= live_chunk_samples {
                                Some(std::mem::take(&mut *g))
                            } else {
                                None
                            }
                        });
                        if let Some(raw_chunk) = chunk {
                            let chunk_16k = resample_to_16k(&raw_chunk, sample_rate);
                            if !chunk_16k.is_empty() {
                                let _ = tx.try_send(chunk_16k);
                            }
                        }
                    }
                } else if mode == CaptureMode::OnDemand {
                    if let Some(t) = idle_since {
                        if t.elapsed() >= Duration::from_secs(LAZY_CLOSE_IDLE_SECS) {
                            break;
                        }
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    drop(stream);
}

/// High-quality anti-aliased resampling to 16 kHz mono using `rubato` FFT/sinc.
pub fn resample_to_16k(input: &[f32], in_rate: u32) -> Vec<f32> {
    if input.is_empty() || in_rate == 0 {
        return Vec::new();
    }
    if in_rate == TARGET_SAMPLE_RATE {
        return input.to_vec();
    }

    if let Ok(resampled) = resample_with_fft(input, in_rate as usize, TARGET_SAMPLE_RATE as usize) {
        return resampled;
    }
    if let Ok(resampled) = resample_with_sinc(input, in_rate as usize, TARGET_SAMPLE_RATE as usize)
    {
        return resampled;
    }

    resample_linear_fallback(input, in_rate)
}

fn resample_with_fft(input: &[f32], in_rate: usize, out_rate: usize) -> Result<Vec<f32>, String> {
    let mut resampler =
        Fft::<f32>::new(in_rate, out_rate, 1024, 1, FixedSync::Input).map_err(|e| e.to_string())?;
    let in_buf = InterleavedSlice::new(input, 1, input.len()).map_err(|e| e.to_string())?;
    let out_cap = resampler.process_all_needed_output_len(input.len());
    let mut out_data = vec![vec![0.0_f32; out_cap]];
    let mut out_buf =
        SequentialSliceOfVecs::new_mut(&mut out_data, 1, out_cap).map_err(|e| e.to_string())?;
    let (_nbr_in, nbr_out) = resampler
        .process_all_into_buffer(&in_buf, &mut out_buf, input.len(), None)
        .map_err(|e| e.to_string())?;
    out_data[0].truncate(nbr_out);
    Ok(std::mem::take(&mut out_data[0]))
}

fn resample_with_sinc(input: &[f32], in_rate: usize, out_rate: usize) -> Result<Vec<f32>, String> {
    let ratio = out_rate as f64 / in_rate as f64;
    let params = SincInterpolationParameters {
        sinc_len: 128,
        f_cutoff: Some(0.95),
        interpolation: SincInterpolationType::Cubic,
        oversampling_factor: 16,
        window: WindowFunction::BlackmanHarris2,
    };
    let mut resampler = Async::<f32>::new_sinc(ratio, 1.0, &params, 1024, 1, FixedAsync::Input)
        .map_err(|e| e.to_string())?;
    let in_buf = InterleavedSlice::new(input, 1, input.len()).map_err(|e| e.to_string())?;
    let out_cap = resampler.process_all_needed_output_len(input.len());
    let mut out_data = vec![vec![0.0_f32; out_cap]];
    let mut out_buf =
        SequentialSliceOfVecs::new_mut(&mut out_data, 1, out_cap).map_err(|e| e.to_string())?;
    let (_nbr_in, nbr_out) = resampler
        .process_all_into_buffer(&in_buf, &mut out_buf, input.len(), None)
        .map_err(|e| e.to_string())?;
    out_data[0].truncate(nbr_out);
    Ok(std::mem::take(&mut out_data[0]))
}

fn resample_linear_fallback(input: &[f32], in_rate: u32) -> Vec<f32> {
    let ratio = in_rate as f64 / TARGET_SAMPLE_RATE as f64;
    let out_len = ((input.len() as f64) / ratio).floor() as usize;
    let mut output = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = input[idx];
        let s1 = input.get(idx + 1).copied().unwrap_or(s0);
        output.push(s0 + (s1 - s0) * frac);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_48khz_and_44_1khz_cleanly_to_16khz() {
        let dur_sec = 0.5_f64;
        let in_48k: Vec<f32> = (0..(48_000 / 2))
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / 48_000.0).sin() * 0.5)
            .collect();
        let out_16k = resample_to_16k(&in_48k, 48_000);
        let expected = (dur_sec * 16_000.0) as usize;
        assert!((out_16k.len() as isize - expected as isize).abs() <= 64);

        let in_44k: Vec<f32> = (0..(44_100 / 2))
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / 44_100.0).sin() * 0.5)
            .collect();
        let out_44_to_16 = resample_to_16k(&in_44k, 44_100);
        assert!((out_44_to_16.len() as isize - expected as isize).abs() <= 64);
    }

    #[test]
    fn chime_gate_toggles_cleanly() {
        let capture = AudioCapture::new();
        let handle = capture.chime_gate_handle();
        assert!(!handle.load(Ordering::Acquire));
        capture.set_chime_gate(true);
        assert!(handle.load(Ordering::Acquire));
        capture.set_chime_gate(false);
        assert!(!handle.load(Ordering::Acquire));
    }
}
