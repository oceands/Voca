pub mod coordinator;
pub mod idle_watcher;

use chrono::Utc;
use std::fs;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;
use uuid::Uuid;

pub use coordinator::DictationCoordinator;
pub use idle_watcher::spawn_idle_unload_watcher;

use crate::audio;
use crate::catalog::model_by_id;
use crate::engine::WorkerRunConfig;
use crate::events::{
    DictationCompletedEvent, ModelUnloadedEvent, PipelineErrorEvent, PipelineStateEvent,
    StreamTextEvent,
};
use crate::managers::{
    AudioManager, DictationEntry, HistoryManager, ModelManager, TranscriptionManager,
};
use crate::notices::{AppNotice, NoticeCenter, NoticeCode, NoticeLevel, NoticeSource};
use crate::paste::{self, PasteError};
use crate::platform::{overlay, tray, tray::TrayVisualState};
use crate::settings::{AppSettings, SettingsManager};
use crate::shortcut::ShortcutManager;
use crate::text;

type LiveStreamOutcome = Option<(String, Option<String>)>;

pub struct LiveStreamHandle {
    join_handle: Option<thread::JoinHandle<LiveStreamOutcome>>,
}

pub struct DictationPipeline {
    live_stream: Mutex<Option<LiveStreamHandle>>,
    last_activity: Mutex<Instant>,
}

impl Default for DictationPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl DictationPipeline {
    pub fn new() -> Self {
        Self {
            live_stream: Mutex::new(None),
            last_activity: Mutex::new(Instant::now()),
        }
    }

    pub fn touch_activity(&self) {
        let mut guard = self
            .last_activity
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *guard = Instant::now();
    }

    pub fn idle_elapsed(&self) -> Duration {
        self.last_activity
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .elapsed()
    }

    pub fn start_recording(&self, app: &AppHandle) -> Result<(), String> {
        let settings_mgr = app.state::<Arc<SettingsManager>>();
        let audio_mgr = app.state::<Arc<AudioManager>>();
        let model_mgr = app.state::<Arc<ModelManager>>();
        let notices = app.state::<Arc<NoticeCenter>>();

        let cfg = settings_mgr.snapshot();
        self.touch_activity();

        let _ = StreamTextEvent {
            committed: String::new(),
            tentative: String::new(),
        }
        .emit(app);

        let model_cfg = cfg.active_model_config();
        let model_id = cfg.selected_model_id.clone();
        let models_dir = model_mgr.models_dir().to_path_buf();
        let spec_supports_live = model_by_id(&model_id)
            .map(|s| s.capabilities.streaming)
            .unwrap_or(false);
        let can_stream = resolve_live_preview_enabled(&cfg, &model_id, spec_supports_live)
            && model_mgr.is_installed(&model_id);

        let (live_tx, live_rx) = if can_stream {
            let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(16);
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };

        if let Err(err) = audio_mgr.start_recording(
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
                NoticeCode::MicrophoneUnavailable
            };
            notices.set(
                Some(app),
                AppNotice::new(
                    code,
                    NoticeLevel::Error,
                    NoticeSource::Dictation,
                    Some(err.clone()),
                ),
            );
            let _ = PipelineErrorEvent(err.clone()).emit(app);
            return Err(err);
        }

        notices.clear(Some(app), NoticeSource::Dictation);
        activate_cancel_shortcut(app, &cfg);
        log::info!("Recording started (mic={})", cfg.advanced.mic_device);

        let _ = PipelineStateEvent("listening".to_string()).emit(app);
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
                    let engine = app_live.state::<Arc<TranscriptionManager>>();
                    match engine.begin_stream(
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
                            log::warn!(
                                "Live preview stream could not start ({err}); will use batch"
                            );
                            return None;
                        }
                    }

                    let mut expanded = false;
                    while let Ok(chunk_16k) = rx.recv() {
                        if chunk_16k.is_empty() {
                            continue;
                        }
                        match engine.feed_stream(&chunk_16k) {
                            Ok((committed, tentative)) => {
                                let has_text =
                                    !committed.trim().is_empty() || !tentative.trim().is_empty();
                                if has_text && !expanded {
                                    expanded = true;
                                    overlay::resize_pill_dims(
                                        &app_live,
                                        true,
                                        &overlay_pos,
                                        548.0,
                                        76.0,
                                        false,
                                    );
                                }
                                let _ = StreamTextEvent {
                                    committed,
                                    tentative,
                                }
                                .emit(&app_live);
                            }
                            Err(err) => {
                                log::warn!(
                                    "Live stream feed failed ({err}); falling back to batch"
                                );
                                engine.reset_stream();
                                return None;
                            }
                        }
                    }

                    match engine.finalize_stream() {
                        Ok((text, lang)) if !text.trim().is_empty() => Some((text, lang)),
                        Ok(_) => None,
                        Err(err) => {
                            log::warn!(
                                "Live stream finalize failed ({err}); falling back to batch"
                            );
                            None
                        }
                    }
                })
                .ok();

            let mut slot = self
                .live_stream
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *slot = Some(LiveStreamHandle { join_handle });
        }

        Ok(())
    }

    pub fn cancel_recording(&self, app: &AppHandle) {
        let settings_mgr = app.state::<Arc<SettingsManager>>();
        let audio_mgr = app.state::<Arc<AudioManager>>();
        let engine = app.state::<Arc<TranscriptionManager>>();

        let cfg = settings_mgr.snapshot();
        deactivate_cancel_shortcut(app);

        let _ = audio_mgr.finish_recording(
            true,
            cfg.advanced.audio_feedback_enabled,
            cfg.advanced.audio_feedback_volume,
        );
        engine.cancel_active();

        let existing_handle = {
            let mut slot = self
                .live_stream
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            slot.take()
        };
        if let Some(mut handle) = existing_handle {
            if let Some(jh) = handle.join_handle.take() {
                let _ = jh.join();
            }
        }

        let _ = StreamTextEvent {
            committed: String::new(),
            tentative: String::new(),
        }
        .emit(app);
        let _ = PipelineStateEvent("idle".to_string()).emit(app);
        overlay::show_idle_dock(app, &cfg.advanced.overlay_position);
        tray::refresh_tray(app, Some(TrayVisualState::Idle));
    }

    pub async fn transcribe_audio_clip(
        &self,
        app: &AppHandle,
        samples_16k: Vec<f32>,
        cfg: &AppSettings,
    ) -> Result<(String, String), String> {
        let audio_mgr = app.state::<Arc<AudioManager>>();
        let model_mgr = app.state::<Arc<ModelManager>>();
        let notices = app.state::<Arc<NoticeCenter>>();

        let models_dir = model_mgr.models_dir().to_path_buf();
        let vad_path = model_mgr.vad_path();
        if !audio_mgr.has_bundled_vad() && !vad_path.is_file() {
            let _ = model_mgr.ensure_vad(app).await;
        }

        let model_id = cfg.selected_model_id.clone();
        if !model_mgr.is_installed(&model_id) {
            let msg = format!(
                "Model '{model_id}' is not downloaded yet. Open the Models tab to download it first."
            );
            notices.set(
                Some(app),
                AppNotice::new(
                    NoticeCode::ModelMissing,
                    NoticeLevel::Error,
                    NoticeSource::Model,
                    Some(model_id),
                ),
            );
            return Err(msg);
        }

        let model_cfg = cfg.active_model_config();
        let raw_input_language = model_cfg.input_language.clone();
        let app_for_task = app.clone();
        let model_id_clone = model_id.clone();
        let cfg_clone = cfg.clone();

        let raw_result = tauri::async_runtime::spawn_blocking(
            move || -> Result<(String, Option<String>), String> {
                let audio_mgr = app_for_task.state::<Arc<AudioManager>>();
                let engine = app_for_task.state::<Arc<TranscriptionManager>>();
                let vad_threshold = cfg_clone.advanced.vad_threshold;
                let raw_peak = samples_16k
                    .iter()
                    .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
                let raw_rms = if samples_16k.is_empty() {
                    0.0
                } else {
                    (samples_16k.iter().map(|&s| s * s).sum::<f32>() / samples_16k.len() as f32)
                        .sqrt()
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
                    let out = audio_mgr.filter_speech(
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
                            && engine.is_any_loaded()
                        {
                            let unloaded = engine.unload_all();
                            let _ = ModelUnloadedEvent(unloaded).emit(&app_for_task);
                        }
                        return Ok((String::new(), None));
                    }
                }

                let chunks = audio::split_long_audio(&speech_samples, &frame_probs, vad_threshold);
                let chunk_count = chunks.len();
                let run_cfg = build_worker_run_config(&cfg_clone);

                let mut parts = Vec::with_capacity(chunk_count);
                let mut detected_lang: Option<String> = None;
                for chunk in chunks {
                    let (text, chunk_lang) = engine.transcribe_batch(
                        &model_id_clone,
                        &models_dir,
                        &model_cfg.compute_device,
                        model_cfg.cpu_threads,
                        &chunk,
                        run_cfg.clone(),
                    )?;
                    if detected_lang.is_none() {
                        if let Some(lang) = chunk_lang {
                            let trimmed = lang.trim();
                            if !trimmed.is_empty() {
                                detected_lang = Some(trimmed.to_string());
                            }
                        }
                    }
                    parts.push(text);
                }

                if cfg_clone.advanced.unload_model_policy == "immediate" {
                    let unloaded = engine.unload_all();
                    let _ = ModelUnloadedEvent(unloaded).emit(&app_for_task);
                }

                let joined = audio::join_transcripts(&parts);
                log::info!(
                    "Raw ASR finished: chunks={}, raw_chars={}, detected_lang={:?}",
                    chunk_count,
                    joined.len(),
                    detected_lang
                );
                Ok((joined, detected_lang))
            },
        )
        .await
        .map_err(|e| e.to_string())
        .and_then(|inner| inner);

        match raw_result {
            Ok((raw_transcript, detected_lang)) => {
                notices.clear(Some(app), NoticeSource::Model);
                let cleaned = text::post_process_text(&raw_transcript, cfg, &raw_input_language);
                let lang_for_entry = resolve_detected_language(
                    &raw_input_language,
                    detected_lang.as_deref(),
                    &cleaned,
                    &cfg.selected_languages,
                );
                log::info!(
                    "Post-processed transcript: raw_chars={}, clean_chars={}, detected_lang={:?}, resolved_lang={}",
                    raw_transcript.len(),
                    cleaned.len(),
                    detected_lang,
                    lang_for_entry
                );
                Ok((cleaned, lang_for_entry))
            }
            Err(err) => {
                let lower = err.to_lowercase();
                let code = if lower.contains("exited unexpectedly")
                    || lower.contains("timed out")
                    || lower.contains("disconnected")
                {
                    NoticeCode::EngineCrash
                } else if lower.contains("load") {
                    NoticeCode::ModelLoadFailed
                } else {
                    NoticeCode::TranscriptionFailed
                };
                notices.set(
                    Some(app),
                    AppNotice::new(
                        code,
                        NoticeLevel::Error,
                        NoticeSource::Model,
                        Some(err.clone()),
                    ),
                );
                Err(err)
            }
        }
    }

    pub async fn stop_and_transcribe(
        &self,
        app: &AppHandle,
    ) -> Result<Option<DictationEntry>, String> {
        let settings_mgr = app.state::<Arc<SettingsManager>>();
        let audio_mgr = app.state::<Arc<AudioManager>>();
        let notices = app.state::<Arc<NoticeCenter>>();
        let history = app.state::<Arc<HistoryManager>>();

        let cfg = settings_mgr.snapshot();
        deactivate_cancel_shortcut(app);
        self.touch_activity();

        let capture = audio_mgr.finish_recording(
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

        let live_handle = self
            .live_stream
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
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

        if capture.input_silent {
            maybe_unload_immediate(app, &cfg).await;
            notices.set(
                Some(app),
                AppNotice::new(
                    NoticeCode::MicrophoneSilent,
                    NoticeLevel::Warning,
                    NoticeSource::Dictation,
                    None,
                ),
            );
            let _ = StreamTextEvent {
                committed: String::new(),
                tentative: String::new(),
            }
            .emit(app);
            let _ = PipelineStateEvent("idle".to_string()).emit(app);
            overlay::show_idle_dock(app, &cfg.advanced.overlay_position);
            tray::refresh_tray(app, Some(TrayVisualState::Idle));
            let _ = PipelineErrorEvent("Microphone returned digital silence".to_string()).emit(app);
            return Ok(None);
        }

        if capture.samples_16k.is_empty() {
            maybe_unload_immediate(app, &cfg).await;
            let _ = StreamTextEvent {
                committed: String::new(),
                tentative: String::new(),
            }
            .emit(app);
            let _ = PipelineStateEvent("idle".to_string()).emit(app);
            overlay::show_idle_dock(app, &cfg.advanced.overlay_position);
            tray::refresh_tray(app, Some(TrayVisualState::Idle));
            return Ok(None);
        }

        let _ = PipelineStateEvent("transcribing".to_string()).emit(app);
        tray::refresh_tray(app, Some(TrayVisualState::Transcribing));

        let target_app = paste::detect_foreground_app(app);
        let entry_id = format!("dict-{}", Uuid::new_v4());
        let wav_name = format!("{entry_id}.wav");
        let wav_path = settings_mgr.recordings_dir().join(&wav_name);
        let samples_for_wav = capture.samples_16k.clone();
        let wav_path_clone = wav_path.clone();
        let wav_saved = tokio::task::spawn_blocking(move || {
            audio::save_wav_16k(&wav_path_clone, &samples_for_wav)
        })
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);

        let (clean_text, lang_for_entry) = if let Some((raw_live, detected_lang)) = live_outcome {
            let model_cfg = cfg.active_model_config();
            let raw_input_language = model_cfg.input_language.clone();
            let cleaned = text::post_process_text(&raw_live, &cfg, &raw_input_language);
            let lang = resolve_detected_language(
                &raw_input_language,
                detected_lang.as_deref(),
                &cleaned,
                &cfg.selected_languages,
            );
            notices.clear(Some(app), NoticeSource::Model);
            maybe_unload_immediate(app, &cfg).await;
            (cleaned, lang)
        } else {
            match self
                .transcribe_audio_clip(app, capture.samples_16k, &cfg)
                .await
            {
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
                        if let Err(db_err) = history.insert(&failed_entry) {
                            log::warn!("Failed to persist retryable dictation entry: {db_err}");
                        } else {
                            let _ = DictationCompletedEvent(failed_entry).emit(app);
                        }
                    }
                    let _ = StreamTextEvent {
                        committed: String::new(),
                        tentative: String::new(),
                    }
                    .emit(app);
                    let _ = PipelineStateEvent("idle".to_string()).emit(app);
                    overlay::show_idle_dock(app, &cfg.advanced.overlay_position);
                    tray::refresh_tray(app, Some(TrayVisualState::Idle));
                    let _ = PipelineErrorEvent(err.clone()).emit(app);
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
            let _ = StreamTextEvent {
                committed: String::new(),
                tentative: String::new(),
            }
            .emit(app);
            let _ = PipelineStateEvent("idle".to_string()).emit(app);
            overlay::show_idle_dock(app, &cfg.advanced.overlay_position);
            tray::refresh_tray(app, Some(TrayVisualState::Idle));
            let _ = PipelineErrorEvent(
                "No speech recognized — check your microphone or lower VAD threshold in Advanced."
                    .to_string(),
            )
            .emit(app);
            return Ok(None);
        }

        let mut post_process_err: Option<String> = None;
        if text::polish::is_configured(&cfg.advanced) {
            match text::polish::polish_transcript(&cfg, &clean_text, Some(&target_app)).await {
                Ok(polished) => {
                    clean_text = polished;
                }
                Err(err) => {
                    log::warn!(
                        "AI polish failed; falling back to normal cleaned transcript: {err}"
                    );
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
            let detail = err.to_string();
            log::warn!("Paste failed: {detail}");
            let code = match err {
                PasteError::BlockedByAdmin(_) => NoticeCode::PasteBlockedByAdmin,
                PasteError::Failed(_) => NoticeCode::PasteFallbackClipboard,
            };
            notices.set(
                Some(app),
                AppNotice::new(
                    code,
                    NoticeLevel::Warning,
                    NoticeSource::Dictation,
                    Some(detail),
                ),
            );
        } else if let Some(pp_err) = post_process_err {
            notices.set(
                Some(app),
                AppNotice::new(
                    NoticeCode::PolishFallback,
                    NoticeLevel::Warning,
                    NoticeSource::Dictation,
                    Some(pp_err),
                ),
            );
        } else {
            notices.clear(Some(app), NoticeSource::Dictation);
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

        if let Err(err) = history.insert(&entry) {
            log::warn!("Failed to persist dictation entry: {err}");
        }
        self.touch_activity();

        let _ = PipelineStateEvent("ready".to_string()).emit(app);
        let _ = DictationCompletedEvent(entry.clone()).emit(app);
        tray::refresh_tray(app, Some(TrayVisualState::Idle));

        let hide_gen = overlay::current_gen();
        overlay::schedule_idle_dock(app, 700, &cfg.advanced.overlay_position);
        let app_hide = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(700)).await;
            if overlay::current_gen() == hide_gen {
                let _ = StreamTextEvent {
                    committed: String::new(),
                    tentative: String::new(),
                }
                .emit(&app_hide);
                let _ = PipelineStateEvent("idle".to_string()).emit(&app_hide);
            }
        });

        Ok(Some(entry))
    }
}

fn activate_cancel_shortcut(app: &AppHandle, settings: &AppSettings) {
    let shortcuts = app.state::<Arc<ShortcutManager>>();
    if settings.general.cancel_on_shortcut {
        shortcuts.set_cancel_shortcut_active(Some(settings.general.cancel_shortcut.clone()));
    } else {
        shortcuts.set_cancel_shortcut_active(None);
    }
}

fn deactivate_cancel_shortcut(app: &AppHandle) {
    app.state::<Arc<ShortcutManager>>()
        .set_cancel_shortcut_active(None);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextScript {
    Latin,
    Arabic,
    Hebrew,
    Devanagari,
    Cyrillic,
    Kana,
    Hangul,
    Cjk,
    Thai,
    Armenian,
}

impl TextScript {
    fn default_language_code(self) -> &'static str {
        match self {
            TextScript::Latin => "en",
            TextScript::Arabic => "ar",
            TextScript::Hebrew => "he",
            TextScript::Devanagari => "hi",
            TextScript::Cyrillic => "ru",
            TextScript::Kana => "ja",
            TextScript::Hangul => "ko",
            TextScript::Cjk => "zh",
            TextScript::Thai => "th",
            TextScript::Armenian => "hy",
        }
    }
}

pub fn normalize_detected_lang_code(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase().replace('_', "-");
    if matches!(lower.as_str(), "auto" | "unknown" | "und") {
        return None;
    }
    if lower == "zh-tw"
        || lower == "zh-hant"
        || lower.starts_with("zh-tw-")
        || lower.starts_with("zh-hant-")
    {
        return Some("zh-TW".to_string());
    }
    let mapped = match lower.as_str() {
        "english" => Some("en"),
        "arabic" => Some("ar"),
        "hindi" | "hindustani" => Some("hi"),
        "nepali" => Some("ne"),
        "chinese" | "mandarin" | "simplified chinese" => Some("zh"),
        "traditional chinese" => Some("zh-TW"),
        "cantonese" => Some("yue"),
        "spanish" => Some("es"),
        "french" => Some("fr"),
        "german" => Some("de"),
        "japanese" => Some("ja"),
        "korean" => Some("ko"),
        "vietnamese" => Some("vi"),
        "polish" => Some("pl"),
        "italian" => Some("it"),
        "russian" => Some("ru"),
        "ukrainian" => Some("uk"),
        "portuguese" => Some("pt"),
        "czech" => Some("cs"),
        "turkish" => Some("tr"),
        "hebrew" => Some("he"),
        "swedish" => Some("sv"),
        "bulgarian" => Some("bg"),
        "dutch" => Some("nl"),
        "danish" => Some("da"),
        "catalan" => Some("ca"),
        "indonesian" => Some("id"),
        "thai" => Some("th"),
        "hungarian" => Some("hu"),
        "armenian" => Some("hy"),
        "urdu" => Some("ur"),
        "persian" | "farsi" => Some("fa"),
        "tagalog" | "filipino" => Some("fil"),
        "norwegian" | "norwegian bokmal" | "bokmal" => Some("nb"),
        "greek" => Some("el"),
        "bengali" | "bangla" => Some("bn"),
        "tamil" => Some("ta"),
        "swahili" => Some("sw"),
        "malay" => Some("ms"),
        "romanian" => Some("ro"),
        "finnish" => Some("fi"),
        "slovak" => Some("sk"),
        "croatian" => Some("hr"),
        "slovenian" => Some("sl"),
        "lithuanian" => Some("lt"),
        "latvian" => Some("lv"),
        "estonian" => Some("et"),
        "serbian" => Some("sr"),
        _ => None,
    };
    if let Some(code) = mapped {
        return Some(code.to_string());
    }

    let primary = lower.split('-').next().unwrap_or(&lower);
    if (2..=3).contains(&primary.len()) && primary.chars().all(|c| c.is_ascii_alphabetic()) {
        let canon = crate::catalog::canonicalize_language_code(&lower);
        if !canon.is_empty() {
            return Some(canon);
        }
    }
    None
}

fn classify_char_script(c: char) -> Option<TextScript> {
    if matches!(
        c,
        '\u{0600}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{08A0}'..='\u{08FF}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}'
    ) {
        Some(TextScript::Arabic)
    } else if matches!(c, '\u{0590}'..='\u{05FF}') {
        Some(TextScript::Hebrew)
    } else if matches!(c, '\u{0900}'..='\u{097F}') {
        Some(TextScript::Devanagari)
    } else if matches!(c, '\u{0400}'..='\u{04FF}') {
        Some(TextScript::Cyrillic)
    } else if matches!(c, '\u{3040}'..='\u{30FF}') {
        Some(TextScript::Kana)
    } else if matches!(c, '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}') {
        Some(TextScript::Hangul)
    } else if matches!(c, '\u{4E00}'..='\u{9FFF}') {
        Some(TextScript::Cjk)
    } else if matches!(c, '\u{0E00}'..='\u{0E7F}') {
        Some(TextScript::Thai)
    } else if matches!(c, '\u{0530}'..='\u{058F}') {
        Some(TextScript::Armenian)
    } else if c.is_ascii_alphabetic()
        || matches!(c, '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}')
    {
        Some(TextScript::Latin)
    } else {
        None
    }
}

fn dominant_text_script(text: &str) -> Option<TextScript> {
    let mut counts = [0usize; 10];
    for c in text.chars() {
        if let Some(script) = classify_char_script(c) {
            let idx = match script {
                TextScript::Latin => 0,
                TextScript::Arabic => 1,
                TextScript::Hebrew => 2,
                TextScript::Devanagari => 3,
                TextScript::Cyrillic => 4,
                TextScript::Kana => 5,
                TextScript::Hangul => 6,
                TextScript::Cjk => 7,
                TextScript::Thai => 8,
                TextScript::Armenian => 9,
            };
            counts[idx] += 1;
        }
    }

    // Japanese mixes Kana + Kanji (CJK); if Kana is present, prioritize Japanese over Chinese.
    if counts[5] > 0 && counts[5] + counts[7] >= counts[0] {
        return Some(TextScript::Kana);
    }

    let scripts = [
        TextScript::Latin,
        TextScript::Arabic,
        TextScript::Hebrew,
        TextScript::Devanagari,
        TextScript::Cyrillic,
        TextScript::Kana,
        TextScript::Hangul,
        TextScript::Cjk,
        TextScript::Thai,
        TextScript::Armenian,
    ];

    counts
        .into_iter()
        .enumerate()
        .filter(|(_, count)| *count > 0)
        .max_by_key(|(_, count)| *count)
        .map(|(idx, _)| scripts[idx])
}

fn lang_matches_script(code: &str, script: TextScript) -> bool {
    let lower = code.to_ascii_lowercase();
    match script {
        TextScript::Arabic => matches!(lower.as_str(), "ar" | "fa" | "ur" | "ps" | "sd"),
        TextScript::Hebrew => matches!(lower.as_str(), "he" | "yi"),
        TextScript::Devanagari => matches!(lower.as_str(), "hi" | "ne" | "mr" | "sa"),
        TextScript::Cyrillic => matches!(
            lower.as_str(),
            "ru" | "uk" | "bg" | "be" | "mk" | "sr" | "kk" | "tg" | "mn" | "tt" | "ba"
        ),
        TextScript::Kana => lower == "ja",
        TextScript::Hangul => lower == "ko",
        TextScript::Cjk => matches!(lower.as_str(), "zh" | "zh-tw" | "ja" | "yue"),
        TextScript::Thai => lower == "th",
        TextScript::Armenian => lower == "hy",
        TextScript::Latin => !matches!(
            lower.as_str(),
            "ar" | "fa"
                | "ur"
                | "ps"
                | "sd"
                | "he"
                | "yi"
                | "hi"
                | "ne"
                | "mr"
                | "sa"
                | "ru"
                | "uk"
                | "bg"
                | "be"
                | "mk"
                | "sr"
                | "kk"
                | "tg"
                | "mn"
                | "tt"
                | "ba"
                | "ja"
                | "ko"
                | "zh"
                | "zh-tw"
                | "yue"
                | "th"
                | "lo"
                | "hy"
                | "bn"
                | "as"
                | "ta"
                | "te"
                | "gu"
                | "pa"
                | "ml"
                | "kn"
                | "si"
                | "km"
                | "my"
                | "ka"
                | "am"
                | "bo"
        ),
    }
}

pub fn resolve_detected_language(
    raw_input_language: &str,
    detected_lang: Option<&str>,
    text: &str,
    selected_languages: &[String],
) -> String {
    let input_trimmed = raw_input_language.trim();
    if !input_trimmed.is_empty() && !input_trimmed.eq_ignore_ascii_case("auto") {
        return normalize_detected_lang_code(input_trimmed)
            .unwrap_or_else(|| input_trimmed.to_ascii_lowercase());
    }

    let normalized_detected = detected_lang.and_then(normalize_detected_lang_code);
    let dominant = dominant_text_script(text);

    match (normalized_detected, dominant) {
        (Some(code), None) => code,
        (Some(code), Some(script)) if lang_matches_script(&code, script) => code,
        (_, Some(script)) => {
            if let Some(matched) = selected_languages.iter().find_map(|raw| {
                let code = normalize_detected_lang_code(raw)?;
                lang_matches_script(&code, script).then_some(code)
            }) {
                matched
            } else {
                script.default_language_code().to_string()
            }
        }
        (None, None) => selected_languages
            .iter()
            .find_map(|raw| normalize_detected_lang_code(raw))
            .unwrap_or_else(|| "en".to_string()),
    }
}

pub fn build_worker_run_config(cfg: &AppSettings) -> WorkerRunConfig {
    let model_cfg = cfg.active_model_config();
    let language = if model_cfg.input_language == "auto" {
        None
    } else {
        let canon = crate::catalog::canonicalize_language_code(&model_cfg.input_language);
        if canon.is_empty() {
            None
        } else {
            Some(canon)
        }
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

pub fn resolve_live_preview_enabled(
    cfg: &AppSettings,
    model_id: &str,
    spec_supports_live: bool,
) -> bool {
    if !spec_supports_live {
        return false;
    }
    cfg.model_configs
        .get(model_id)
        .map(|m| m.live_preview_enabled)
        .unwrap_or(true)
}

async fn maybe_unload_immediate(app: &AppHandle, cfg: &AppSettings) {
    if cfg.advanced.unload_model_policy != "immediate" {
        return;
    }
    let app_clone = app.clone();
    let unloaded = tokio::task::spawn_blocking(move || {
        let engine = app_clone.state::<Arc<TranscriptionManager>>();
        if engine.is_any_loaded() {
            (true, engine.unload_all())
        } else {
            (false, None)
        }
    })
    .await
    .unwrap_or((false, None));
    if unloaded.0 {
        let _ = ModelUnloadedEvent(unloaded.1).emit(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ModelConfig;

    #[test]
    fn live_preview_defaults_to_catalog_capability_unless_explicitly_disabled() {
        let mut cfg = AppSettings::default();
        assert!(resolve_live_preview_enabled(&cfg, "whisper-small", true));
        assert!(!resolve_live_preview_enabled(&cfg, "whisper-small", false));

        let mut explicit = ModelConfig::default();
        explicit.live_preview_enabled = false;
        cfg.model_configs
            .insert("whisper-small".to_string(), explicit);
        assert!(!resolve_live_preview_enabled(&cfg, "whisper-small", true));
    }

    #[test]
    fn resolve_detected_language_infers_english_instead_of_first_selected_arabic() {
        let selected = vec!["ar".to_string(), "en".to_string()];

        assert_eq!(
            resolve_detected_language("auto", None, "Hello world this is a test", &selected),
            "en"
        );
        assert_eq!(
            resolve_detected_language("auto", Some("ar"), "Hello world this is a test", &selected),
            "en"
        );
        assert_eq!(
            resolve_detected_language("auto", None, "مرحبا بالعالم", &selected),
            "ar"
        );
        assert_eq!(
            resolve_detected_language("auto", Some("English"), "Hello world", &selected),
            "en"
        );
        assert_eq!(
            resolve_detected_language("auto", Some("fr-FR"), "Bonjour tout le monde", &selected),
            "fr"
        );
        assert_eq!(
            resolve_detected_language("ar", Some("en"), "Hello world", &selected),
            "ar"
        );
    }
}
