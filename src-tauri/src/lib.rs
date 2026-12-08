mod audio;
mod commands;
mod coordinator;
mod downloader;
pub mod engine;
mod history;
mod notices;
mod overlay;
mod paste;
mod permissions;
mod post_process;
mod settings;
mod shortcut;
mod text;
mod tray;

use audio::AudioManager;
use chrono::Utc;
use coordinator::DictationCoordinator;
use downloader::{ensure_silero_vad, is_model_installed, model_spec, DownloadHandle};
use engine::{TranscriptionManager, WorkerRunConfig};
use history::{DictationEntry, HistoryStore};
use notices::{AppNotice, NoticeCenter, NoticeCode, NoticeLevel, NoticeSource};
use paste::PasteError;
use serde::Serialize;
use settings::AppSettings;
use shortcut::ShortcutManager;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tray::TrayVisualState;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamTextPayload {
    pub committed: String,
    pub tentative: String,
}

pub struct LiveStreamHandle {
    join_handle: Option<thread::JoinHandle<Option<(String, Option<String>)>>>,
}

pub struct VocaState {
    pub data_dir: PathBuf,
    pub io_lock: Mutex<()>,
    pub settings: RwLock<AppSettings>,
    pub history: HistoryStore,
    pub notices: NoticeCenter,
    pub coordinator: DictationCoordinator,
    pub shortcuts: ShortcutManager,
    pub audio: AudioManager,
    pub engine: TranscriptionManager,
    pub live_stream: Mutex<Option<LiveStreamHandle>>,
    pub active_downloads: Mutex<HashMap<String, DownloadHandle>>,
    pub last_activity: Mutex<Instant>,
}

impl VocaState {
    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("voca.db")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.data_dir.join("models")
    }

    pub fn recordings_dir(&self) -> PathBuf {
        self.data_dir.join("recordings")
    }

    pub fn ensure_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.models_dir()).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.recordings_dir()).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn current_settings(&self) -> AppSettings {
        self.settings
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn touch_activity(&self) {
        if let Ok(mut guard) = self.last_activity.lock() {
            *guard = Instant::now();
        }
    }
}

fn activate_cancel_shortcut(app: &AppHandle, settings: &AppSettings) {
    let state = app.state::<VocaState>();
    if settings.general.cancel_on_shortcut {
        state
            .shortcuts
            .set_cancel_shortcut_active(Some(settings.general.cancel_shortcut.clone()));
    } else {
        state.shortcuts.set_cancel_shortcut_active(None);
    }
}

fn deactivate_cancel_shortcut(app: &AppHandle) {
    app.state::<VocaState>()
        .shortcuts
        .set_cancel_shortcut_active(None);
}

fn build_worker_run_config(cfg: &AppSettings) -> WorkerRunConfig {
    let model_cfg = cfg.active_model_config();
    let language = if model_cfg.input_language == "auto" {
        None
    } else {
        Some(
            model_cfg
                .input_language
                .split('-')
                .next()
                .unwrap_or("en")
                .to_string(),
        )
    };
    WorkerRunConfig {
        language,
        preferred_languages: cfg.selected_languages.clone(),
        translate: model_cfg.translate_to_english,
        temperature: model_cfg.temperature,
        initial_prompt: model_cfg.initial_prompt.clone(),
        custom_words: cfg.dictionary_target_words(),
        smart_punctuation: model_cfg.smart_punctuation,
        itn: model_cfg.itn,
    }
}

fn resolve_live_preview_enabled(cfg: &AppSettings, model_id: &str, spec_supports_live: bool) -> bool {
    if !spec_supports_live {
        return false;
    }
    cfg.model_configs
        .get(model_id)
        .map(|m| m.live_preview_enabled)
        .unwrap_or(true)
}

pub fn start_recording_internal(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<VocaState>();
    let cfg = state.current_settings();
    state.touch_activity();

    let _ = app.emit(
        "voca://stream-text",
        StreamTextPayload {
            committed: String::new(),
            tentative: String::new(),
        },
    );

    let model_cfg = cfg.active_model_config();
    let model_id = cfg.selected_model_id.clone();
    let models_dir = state.models_dir();
    let spec_supports_live = model_spec(&model_id).map(|s| s.live_preview).unwrap_or(false);
    let can_stream = resolve_live_preview_enabled(&cfg, &model_id, spec_supports_live)
        && is_model_installed(&models_dir, &model_id);

    let (live_tx, live_rx) = if can_stream {
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(16);
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };

    if let Err(err) = state.audio.start_recording(
        app.clone(),
        Some(cfg.advanced.mic_device.clone()),
        cfg.advanced.audio_feedback_enabled,
        cfg.advanced.audio_feedback_volume,
        cfg.advanced.mute_while_recording,
        live_tx,
    ) {
        let code = if err.to_lowercase().contains("permission") {
            NoticeCode::MicPermissionDenied
        } else {
            NoticeCode::NoMicrophone
        };
        state.notices.set(
            Some(app),
            AppNotice::new(code, NoticeLevel::Error, NoticeSource::Dictation, err.clone()),
        );
        let _ = app.emit("voca://pipeline-error", err.clone());
        return Err(err);
    }

    state.notices.clear(Some(app), NoticeSource::Dictation);
    activate_cancel_shortcut(app, &cfg);
    log::info!("Recording started (mic={})", cfg.advanced.mic_device);

    let _ = app.emit("voca://pipeline-state", "listening");
    overlay::show_pill(app, &cfg.advanced.overlay_position, false);
    tray::refresh_tray(app, Some(TrayVisualState::Recording));

    if let Some(rx) = live_rx {
        let app_live = app.clone();
        let compute_dev = model_cfg.compute_device.clone();
        let n_threads = model_cfg.cpu_threads;
        let latency_ms = model_cfg.chunk_latency_ms;
        let run_cfg = build_worker_run_config(&cfg);
        let overlay_pos = cfg.advanced.overlay_position.clone();

        let join_handle = thread::Builder::new()
            .name("voca-live-stream".to_string())
            .spawn(move || -> Option<(String, Option<String>)> {
                let st = app_live.state::<VocaState>();
                match st.engine.begin_stream(
                    &model_id,
                    &models_dir,
                    &compute_dev,
                    n_threads,
                    run_cfg,
                    latency_ms,
                ) {
                    Ok(true) => {}
                    Ok(false) => return None,
                    Err(err) => {
                        log::warn!("Live preview stream could not start ({err}); will use batch");
                        return None;
                    }
                }

                let mut expanded = false;
                while let Ok(chunk_16k) = rx.recv() {
                    if chunk_16k.is_empty() {
                        continue;
                    }
                    match st.engine.feed_stream(&chunk_16k) {
                        Ok((committed, tentative)) => {
                            let has_text = !committed.trim().is_empty() || !tentative.trim().is_empty();
                            if has_text && !expanded {
                                expanded = true;
                                overlay::resize_pill_dims(&app_live, true, &overlay_pos, 548.0, 76.0, false);
                            }
                            let _ = app_live.emit(
                                "voca://stream-text",
                                StreamTextPayload {
                                    committed,
                                    tentative,
                                },
                            );
                        }
                        Err(err) => {
                            log::warn!("Live stream feed failed ({err}); falling back to batch");
                            st.engine.reset_stream();
                            return None;
                        }
                    }
                }

                match st.engine.finalize_stream() {
                    Ok((text, lang)) if !text.trim().is_empty() => Some((text, lang)),
                    Ok(_) => None,
                    Err(err) => {
                        log::warn!("Live stream finalize failed ({err}); falling back to batch");
                        None
                    }
                }
            })
            .ok();

        if let Ok(mut slot) = state.live_stream.lock() {
            *slot = Some(LiveStreamHandle { join_handle });
        }
    }

    Ok(())
}

pub fn cancel_recording_internal(app: &AppHandle) {
    let state = app.state::<VocaState>();
    let cfg = state.current_settings();
    deactivate_cancel_shortcut(app);

    let _ = state.audio.finish_recording(
        true,
        cfg.advanced.audio_feedback_enabled,
        cfg.advanced.audio_feedback_volume,
    );
    state.engine.cancel_active();
    if let Ok(mut slot) = state.live_stream.lock() {
        if let Some(mut handle) = slot.take() {
            if let Some(jh) = handle.join_handle.take() {
                let _ = jh.join();
            }
        }
    }
    let _ = app.emit(
        "voca://stream-text",
        StreamTextPayload {
            committed: String::new(),
            tentative: String::new(),
        },
    );
    let _ = app.emit("voca://pipeline-state", "idle");
    overlay::hide_pill_now(app);
    tray::refresh_tray(app, Some(TrayVisualState::Idle));
}

async fn maybe_unload_immediate(app: &AppHandle, cfg: &AppSettings) {
    if cfg.advanced.unload_model_policy != "immediate" {
        return;
    }
    let app_clone = app.clone();
    let unloaded = tokio::task::spawn_blocking(move || {
        let state = app_clone.state::<VocaState>();
        if state.engine.is_any_loaded() {
            state.engine.unload_all();
            true
        } else {
            false
        }
    })
    .await
    .unwrap_or(false);
    if unloaded {
        let _ = app.emit("voca://model-unloaded", ());
    }
}

pub async fn transcribe_audio_clip(
    app: &AppHandle,
    samples_16k: Vec<f32>,
    cfg: &AppSettings,
) -> Result<(String, String), String> {
    let state = app.state::<VocaState>();
    let models_dir = state.models_dir();
    let vad_path = downloader::vad_model_path(&models_dir);
    if !state.audio.has_bundled_vad() && !vad_path.is_file() {
        let _ = ensure_silero_vad(app, &models_dir).await;
    }

    let model_id = cfg.selected_model_id.clone();
    if !is_model_installed(&models_dir, &model_id) {
        let msg = format!(
            "Model '{model_id}' is not downloaded yet. Open the Models tab to download it first."
        );
        state.notices.set(
            Some(app),
            AppNotice::new(
                NoticeCode::ModelMissing,
                NoticeLevel::Error,
                NoticeSource::Model,
                msg.clone(),
            ),
        );
        return Err(msg);
    }

    let model_cfg = cfg.active_model_config();
    let lang_for_entry = if model_cfg.input_language == "auto" {
        cfg.selected_languages
            .first()
            .cloned()
            .unwrap_or_else(|| "en".to_string())
    } else {
        model_cfg.input_language.clone()
    };

    let raw_input_language = model_cfg.input_language.clone();
    let app_for_task = app.clone();
    let model_id_clone = model_id.clone();
    let models_dir_for_task = models_dir.clone();
    let cfg_clone = cfg.clone();

    let raw_transcript = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let state = app_for_task.state::<VocaState>();
        let vad_threshold = cfg_clone.advanced.vad_threshold;
        let raw_peak = samples_16k
            .iter()
            .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        let raw_rms = if samples_16k.is_empty() {
            0.0
        } else {
            (samples_16k.iter().map(|&s| s * s).sum::<f32>() / samples_16k.len() as f32).sqrt()
        };
        log::info!(
            "Transcribing clip: samples={}, dur={:.2}s, peak={:.4}, rms={:.4}, model={}, vad={}",
            samples_16k.len(),
            samples_16k.len() as f64 / 16_000.0,
            raw_peak,
            raw_rms,
            model_id_clone,
            model_cfg.vad_filter
        );

        let (mut speech_samples, mut frame_probs) = if model_cfg.vad_filter {
            let out = state.audio.filter_speech(
                &samples_16k,
                &vad_path,
                vad_threshold,
                model_cfg.live_preview_enabled,
            );
            (out.speech_samples, out.frame_probs)
        } else {
            (samples_16k.clone(), Vec::new())
        };

        if speech_samples.len() < 1600 {
            if model_cfg.vad_filter && samples_16k.len() >= 1600 && raw_peak >= 0.01 {
                log::warn!(
                    "VAD kept {} samples (<1600) on non-silent audio (peak={:.4}); falling back to raw audio for transcription",
                    speech_samples.len(),
                    raw_peak
                );
                speech_samples = samples_16k;
                frame_probs = Vec::new();
            } else {
                if cfg_clone.advanced.unload_model_policy == "immediate"
                    && state.engine.is_any_loaded()
                {
                    state.engine.unload_all();
                    let _ = app_for_task.emit("voca://model-unloaded", ());
                }
                return Ok(String::new());
            }
        }

        let chunks = audio::split_long_audio(&speech_samples, &frame_probs, vad_threshold);
        let chunk_count = chunks.len();
        let run_cfg = build_worker_run_config(&cfg_clone);

        let mut parts = Vec::with_capacity(chunk_count);
        for chunk in chunks {
            let (text, _detected_lang) = state.engine.transcribe_batch(
                &model_id_clone,
                &models_dir_for_task,
                &model_cfg.compute_device,
                model_cfg.cpu_threads,
                &chunk,
                run_cfg.clone(),
            )?;
            parts.push(text);
        }

        if cfg_clone.advanced.unload_model_policy == "immediate" {
            state.engine.unload_all();
            let _ = app_for_task.emit("voca://model-unloaded", ());
        }

        let joined = audio::join_transcripts(&parts);
        log::info!(
            "Raw ASR finished: chunks={}, raw_chars={}",
            chunk_count,
            joined.len()
        );
        Ok(joined)
    })
    .await
    .map_err(|e| e.to_string())
    .and_then(|inner| inner);

    match raw_transcript {
        Ok(text) => {
            state.notices.clear(Some(app), NoticeSource::Model);
            let cleaned = text::post_process_text(&text, cfg, &raw_input_language);
            log::info!(
                "Post-processed transcript: raw_chars={}, clean_chars={}",
                text.len(),
                cleaned.len()
            );
            Ok((cleaned, lang_for_entry))
        }
        Err(err) => {
            let code = if err.to_lowercase().contains("load") {
                NoticeCode::ModelLoadFailed
            } else {
                NoticeCode::TranscriptionFailed
            };
            state.notices.set(
                Some(app),
                AppNotice::new(code, NoticeLevel::Error, NoticeSource::Model, err.clone()),
            );
            Err(err)
        }
    }
}

pub async fn stop_and_transcribe_internal(app: AppHandle) -> Result<Option<DictationEntry>, String> {
    let state = app.state::<VocaState>();
    let cfg = state.current_settings();
    deactivate_cancel_shortcut(&app);
    state.touch_activity();

    let capture = state.audio.finish_recording(
        false,
        cfg.advanced.audio_feedback_enabled,
        cfg.advanced.audio_feedback_volume,
    )?;
    log::info!(
        "Capture finished: samples_16k={}, duration_sec={:.2}, input_silent={}",
        capture.samples_16k.len(),
        capture.duration_sec,
        capture.input_silent
    );

    let live_handle = state
        .live_stream
        .lock()
        .ok()
        .and_then(|mut g| g.take());
    let live_outcome = if let Some(mut handle) = live_handle {
        if let Some(jh) = handle.join_handle.take() {
            tokio::task::spawn_blocking(move || jh.join().ok().flatten())
                .await
                .ok()
                .flatten()
        } else {
            None
        }
    } else {
        None
    };
    let overlay_pos = cfg.advanced.overlay_position.clone();

    if capture.input_silent {
        maybe_unload_immediate(&app, &cfg).await;
        let msg = "Microphone returned digital silence — check your input device or hardware mute switch.".to_string();
        state.notices.set(
            Some(&app),
            AppNotice::new(
                NoticeCode::MicrophoneSilent,
                NoticeLevel::Warning,
                NoticeSource::Dictation,
                msg.clone(),
            ),
        );
        let _ = app.emit(
            "voca://stream-text",
            StreamTextPayload {
                committed: String::new(),
                tentative: String::new(),
            },
        );
        let _ = app.emit("voca://pipeline-state", "idle");
        overlay::hide_pill_now(&app);
        tray::refresh_tray(&app, Some(TrayVisualState::Idle));
        let _ = app.emit("voca://pipeline-error", msg);
        return Ok(None);
    }

    if capture.samples_16k.is_empty() {
        maybe_unload_immediate(&app, &cfg).await;
        let _ = app.emit(
            "voca://stream-text",
            StreamTextPayload {
                committed: String::new(),
                tentative: String::new(),
            },
        );
        let _ = app.emit("voca://pipeline-state", "idle");
        overlay::hide_pill_now(&app);
        tray::refresh_tray(&app, Some(TrayVisualState::Idle));
        return Ok(None);
    }

    let _ = app.emit("voca://pipeline-state", "transcribing");
    tray::refresh_tray(&app, Some(TrayVisualState::Transcribing));

    let target_app = paste::detect_foreground_app(&app);
    let entry_id = format!("dict-{}", Uuid::new_v4());
    let wav_name = format!("{entry_id}.wav");
    let wav_path = state.recordings_dir().join(&wav_name);
    let samples_for_wav = capture.samples_16k.clone();
    let wav_path_clone = wav_path.clone();
    let wav_saved = tokio::task::spawn_blocking(move || audio::save_wav_16k(&wav_path_clone, &samples_for_wav))
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);

    let (clean_text, lang_for_entry) = if let Some((raw_live, detected_lang)) = live_outcome {
        let model_cfg = cfg.active_model_config();
        let raw_input_language = model_cfg.input_language.clone();
        let lang = if raw_input_language == "auto" {
            detected_lang
                .or_else(|| cfg.selected_languages.first().cloned())
                .unwrap_or_else(|| "en".to_string())
        } else {
            raw_input_language.clone()
        };
        let cleaned = text::post_process_text(&raw_live, &cfg, &raw_input_language);
        state.notices.clear(Some(&app), NoticeSource::Model);
        maybe_unload_immediate(&app, &cfg).await;
        (cleaned, lang)
    } else {
        match transcribe_audio_clip(&app, capture.samples_16k, &cfg).await {
            Ok(res) => res,
            Err(err) => {
                if wav_saved {
                    let model_id = cfg.selected_model_id.clone();
                    let fallback_lang = cfg
                        .selected_languages
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "en".to_string());
                    let failed_entry = DictationEntry {
                        id: entry_id.clone(),
                        text: format!("[Transcription failed — click Retry] {err}"),
                        created_at: Utc::now().to_rfc3339(),
                        duration_sec: (capture.duration_sec * 10.0).round() / 10.0,
                        word_count: 0,
                        model_id: model_id.clone(),
                        model_name: model_id,
                        language: fallback_lang,
                        target_app: Some(target_app.clone()),
                        audio_file: Some(wav_name.clone()),
                        saved: false,
                    };
                    if let Err(db_err) = state.history.insert(&failed_entry) {
                        log::warn!("Failed to persist retryable dictation entry: {db_err}");
                    } else {
                        let _ = app.emit("voca://dictation-complete", failed_entry);
                    }
                }
                let _ = app.emit(
                    "voca://stream-text",
                    StreamTextPayload {
                        committed: String::new(),
                        tentative: String::new(),
                    },
                );
                let _ = app.emit("voca://pipeline-state", "idle");
                overlay::hide_pill_now(&app);
                tray::refresh_tray(&app, Some(TrayVisualState::Idle));
                let _ = app.emit("voca://pipeline-error", err.clone());
                return Err(err);
            }
        }
    };

    let mut clean_text = clean_text.trim().to_string();
    if clean_text.is_empty() {
        log::info!("Transcription returned empty text; discarding clip");
        if wav_saved {
            let _ = fs::remove_file(&wav_path);
        }
        let _ = app.emit(
            "voca://stream-text",
            StreamTextPayload {
                committed: String::new(),
                tentative: String::new(),
            },
        );
        let _ = app.emit("voca://pipeline-state", "idle");
        overlay::hide_pill_now(&app);
        tray::refresh_tray(&app, Some(TrayVisualState::Idle));
        let _ = app.emit(
            "voca://pipeline-error",
            "No speech recognized — check your microphone or lower VAD threshold in Advanced.",
        );
        return Ok(None);
    }

    let mut post_process_err: Option<String> = None;
    if post_process::is_configured(&cfg.advanced) {
        match post_process::polish_transcript(&cfg, &clean_text, Some(&target_app)).await {
            Ok(polished) => {
                clean_text = polished;
            }
            Err(err) => {
                log::warn!("AI polish failed; falling back to normal cleaned transcript: {err}");
                post_process_err = Some(err);
            }
        }
    }

    let app_paste = app.clone();
    let text_for_paste = clean_text.clone();
    let paste_method = cfg.advanced.paste_method.clone();
    let paste_res = tokio::task::spawn_blocking(move || {
        paste::inject_text(&app_paste, &text_for_paste, &paste_method)
    })
    .await
    .map_err(|e| PasteError::Failed(format!("Paste task failed: {e}")))
    .and_then(|inner| inner);

    if let Err(err) = paste_res {
        let msg = err.to_string();
        log::warn!("Paste failed: {msg}");
        let code = match err {
            PasteError::BlockedByAdmin(_) => NoticeCode::PasteBlockedAdmin,
            PasteError::Failed(_) => NoticeCode::PasteFailed,
        };
        state.notices.set(
            Some(&app),
            AppNotice::new(code, NoticeLevel::Warning, NoticeSource::Dictation, msg),
        );
    } else if let Some(pp_err) = post_process_err {
        state.notices.set(
            Some(&app),
            AppNotice::new(
                NoticeCode::PostProcessFailed,
                NoticeLevel::Warning,
                NoticeSource::Dictation,
                format!("AI Polish failed ({pp_err}) — pasted the normal transcript instead."),
            ),
        );
    } else {
        state.notices.clear(Some(&app), NoticeSource::Dictation);
    }

    let word_count = clean_text.split_whitespace().count();
    let model_id = cfg.selected_model_id.clone();
    let entry = DictationEntry {
        id: entry_id,
        text: clean_text,
        created_at: Utc::now().to_rfc3339(),
        duration_sec: (capture.duration_sec * 10.0).round() / 10.0,
        word_count,
        model_id: model_id.clone(),
        model_name: model_id,
        language: lang_for_entry,
        target_app: Some(target_app),
        audio_file: if wav_saved { Some(wav_name) } else { None },
        saved: false,
    };

    if let Err(err) = state.history.insert(&entry) {
        log::warn!("Failed to persist dictation entry: {err}");
    }
    state.touch_activity();

    let _ = app.emit("voca://pipeline-state", "ready");
    let _ = app.emit("voca://dictation-complete", entry.clone());
    tray::refresh_tray(&app, Some(TrayVisualState::Idle));

    let hide_gen = overlay::current_gen();
    let _ = overlay_pos;
    overlay::schedule_hide_pill(&app, 700);
    let app_hide = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if overlay::current_gen() == hide_gen {
            let _ = app_hide.emit(
                "voca://stream-text",
                StreamTextPayload {
                    committed: String::new(),
                    tentative: String::new(),
                },
            );
            let _ = app_hide.emit("voca://pipeline-state", "idle");
        }
    });

    Ok(Some(entry))
}

#[cfg(windows)]
fn disable_browser_accelerators(win: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings3;
    use windows_core::Interface;

    let _ = win.with_webview(|wv| unsafe {
        if let Ok(core) = wv.controller().CoreWebView2() {
            if let Ok(settings) = core.Settings() {
                if let Ok(settings3) = settings.cast::<ICoreWebView2Settings3>() {
                    let _ = settings3.SetAreBrowserAcceleratorKeysEnabled(false);
                }
            }
        }
    });
}

fn spawn_idle_unload_watcher(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("voca-idle-unload".to_string())
        .spawn(move || loop {
            thread::sleep(Duration::from_secs(15));
            let state = app.state::<VocaState>();
            state.audio.release_idle_mic();

            if state.audio.is_recording() || state.coordinator.is_busy() {
                continue;
            }
            if !state.engine.is_any_loaded() {
                continue;
            }
            let cfg = state.current_settings();
            let Some(timeout) = cfg.unload_timeout() else {
                continue;
            };
            let idle_for = state
                .last_activity
                .lock()
                .map(|t| t.elapsed())
                .unwrap_or(Duration::ZERO);
            if idle_for >= timeout {
                log::info!(
                    "Unloading active model after {:?} idle (policy {})",
                    idle_for,
                    cfg.advanced.unload_model_policy
                );
                state.engine.unload_all();
                let _ = app.emit("voca://model-unloaded", ());
            }
        });
}

pub fn set_macos_dock_visible(app: &AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    {
        let policy = if visible {
            tauri::ActivationPolicy::Regular
        } else {
            tauri::ActivationPolicy::Accessory
        };
        let _ = app.set_activation_policy(policy);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, visible);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(500_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            set_macos_dock_visible(app, true);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build());

    #[cfg(target_os = "macos")]
    {
        builder = builder.plugin(tauri_nspanel::init());
    }

    builder
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let app_handle = window.app_handle();
                    let state = app_handle.state::<VocaState>();
                    if state.current_settings().advanced.show_tray {
                        api.prevent_close();
                        let _ = window.hide();
                        set_macos_dock_visible(app_handle, false);
                    }
                }
            }
        })
        .setup(|app| {
            let _ = transcribe_cpp::init_backends_with(
                None::<&PathBuf>,
                transcribe_cpp::BackendMask::for_backend(transcribe_cpp::Backend::Cpu),
            );

            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| {
                dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("Voca")
            });

            fs::create_dir_all(&data_dir)?;
            let settings_path = data_dir.join("settings.json");
            let initial_settings = AppSettings::load_from_path(&settings_path).unwrap_or_default();
            let history = HistoryStore::open(&data_dir)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

            let voca_state = VocaState {
                data_dir,
                io_lock: Mutex::new(()),
                settings: RwLock::new(initial_settings.clone()),
                history,
                notices: NoticeCenter::new(),
                coordinator: DictationCoordinator::new(),
                shortcuts: ShortcutManager::new(),
                audio: AudioManager::new(),
                engine: TranscriptionManager::new(),
                live_stream: Mutex::new(None),
                active_downloads: Mutex::new(HashMap::new()),
                last_activity: Mutex::new(Instant::now()),
            };
            let _ = voca_state.ensure_dirs();

            if let Ok(res_dir) = app.path().resource_dir() {
                for candidate in [
                    res_dir
                        .join("resources")
                        .join("models")
                        .join("silero-vad-v6.2-F32.gguf"),
                    res_dir.join("models").join("silero-vad-v6.2-F32.gguf"),
                ] {
                    if candidate.is_file() {
                        voca_state.audio.set_bundled_vad_path(candidate);
                        break;
                    }
                }
            }

            app.manage(voca_state);
            log::info!(
                "Voca starting (model={}, shortcut={}, behavior={}, data_dir={})",
                initial_settings.selected_model_id,
                initial_settings.general.transcribe_shortcut,
                initial_settings.general.shortcut_behavior,
                app.state::<VocaState>().data_dir.display()
            );

            app.state::<VocaState>()
                .coordinator
                .start(app.handle().clone());

            #[cfg(target_os = "macos")]
            {
                if handy_keys::check_accessibility() {
                    app.state::<VocaState>()
                        .shortcuts
                        .start(
                            app.handle().clone(),
                            initial_settings.general.transcribe_shortcut.clone(),
                        );
                } else {
                    log::warn!(
                        "macOS Accessibility permission not yet granted; deferring global shortcut listener startup"
                    );
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                app.state::<VocaState>()
                    .shortcuts
                    .start(
                        app.handle().clone(),
                        initial_settings.general.transcribe_shortcut.clone(),
                    );
            }
            spawn_idle_unload_watcher(app.handle().clone());

            if let Some(main_win) = app.get_webview_window("main") {
                #[cfg(windows)]
                disable_browser_accelerators(&main_win);

                if initial_settings.advanced.start_hidden {
                    let _ = main_win.hide();
                    if initial_settings.advanced.show_tray {
                        set_macos_dock_visible(app.handle(), false);
                    }
                } else {
                    set_macos_dock_visible(app.handle(), true);
                    let _ = main_win.unminimize();
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
            }

            if let Some(pill_win) = app.get_webview_window("pill") {
                overlay::init_pill_window(&pill_win);
            }

            tray::setup_tray(app.handle())?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_paths,
            commands::load_settings,
            commands::save_settings,
            commands::set_pill_state,
            commands::resize_pill_window,
            commands::start_shortcut_recording,
            commands::stop_shortcut_recording,
            commands::open_data_dir,
            commands::open_models_dir,
            commands::open_log_dir,
            commands::get_notices,
            commands::dismiss_notice,
            commands::test_llm_connection,
            commands::get_permission_status,
            commands::open_accessibility_settings,
            commands::request_microphone_permission,
            commands::check_for_updates,
            commands::audio::list_audio_devices,
            commands::audio::start_recording,
            commands::audio::stop_and_transcribe,
            commands::audio::cancel_recording,
            commands::audio::play_test_chime,
            commands::models::list_installed_models,
            commands::models::list_partial_models,
            commands::models::download_model,
            commands::models::cancel_model_download,
            commands::models::delete_model_files,
            commands::models::unload_active_model,
            commands::history::load_dictations,
            commands::history::save_dictation,
            commands::history::delete_dictation,
            commands::history::clear_dictations,
            commands::history::play_dictation_audio,
            commands::history::retry_dictation,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Voca");
}

#[cfg(test)]
mod tests {
    use super::*;
    use settings::ModelConfig;

    #[test]
    fn live_preview_defaults_to_registry_capability_unless_explicitly_disabled() {
        let mut cfg = AppSettings::default();
        assert!(resolve_live_preview_enabled(&cfg, "whisper-small", true));
        assert!(!resolve_live_preview_enabled(&cfg, "whisper-small", false));

        let mut explicit = ModelConfig::default();
        explicit.live_preview_enabled = false;
        cfg.model_configs.insert("whisper-small".to_string(), explicit);
        assert!(!resolve_live_preview_enabled(&cfg, "whisper-small", true));
    }
}
