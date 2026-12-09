use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::audio;
use crate::managers::{DictationEntry, HistoryManager};
use crate::pipeline::DictationPipeline;
use crate::settings::SettingsManager;

#[tauri::command]
#[specta::specta]
pub fn load_dictations(
    history: State<'_, Arc<HistoryManager>>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Vec<DictationEntry>, String> {
    history.list(limit, offset)
}

#[tauri::command]
#[specta::specta]
pub fn save_dictation(
    history: State<'_, Arc<HistoryManager>>,
    entry: DictationEntry,
) -> Result<Vec<DictationEntry>, String> {
    history.insert(&entry)?;
    history.list(None, None)
}

#[tauri::command]
#[specta::specta]
pub fn delete_dictation(
    history: State<'_, Arc<HistoryManager>>,
    id: String,
) -> Result<Vec<DictationEntry>, String> {
    history.delete(&id)?;
    history.list(None, None)
}

#[tauri::command]
#[specta::specta]
pub fn clear_dictations(history: State<'_, Arc<HistoryManager>>) -> Result<(), String> {
    history.clear()
}

#[tauri::command]
#[specta::specta]
pub fn play_dictation_audio(
    history: State<'_, Arc<HistoryManager>>,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    audio_file: String,
    volume: Option<f32>,
) -> Result<(), String> {
    let file_name = Path::new(&audio_file)
        .file_name()
        .ok_or_else(|| "Invalid audio file name".to_string())?;
    let target = history.data_dir().join("recordings").join(file_name);
    let vol = volume.unwrap_or_else(|| settings_mgr.snapshot().advanced.audio_feedback_volume);
    audio::play_wav_file(&target, vol.max(0.5))
}

#[tauri::command]
#[specta::specta]
pub async fn retry_dictation(
    app: AppHandle,
    history: State<'_, Arc<HistoryManager>>,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    pipeline: State<'_, Arc<DictationPipeline>>,
    id: String,
) -> Result<DictationEntry, String> {
    let existing = history
        .get(&id)?
        .ok_or_else(|| format!("Dictation '{id}' not found"))?;
    let rel_audio = existing
        .audio_file
        .clone()
        .ok_or_else(|| "No saved audio recording for this dictation".to_string())?;

    let file_name = Path::new(&rel_audio)
        .file_name()
        .ok_or_else(|| "Invalid audio file name".to_string())?;
    let wav_path = history.data_dir().join("recordings").join(file_name);
    if !wav_path.is_file() {
        return Err("Saved audio recording file is missing on disk".to_string());
    }

    let wav_path_clone = wav_path.clone();
    let samples_16k = tokio::task::spawn_blocking(move || audio::load_wav_16k(&wav_path_clone))
        .await
        .map_err(|e| format!("Failed to read WAV task: {e}"))??;

    let cfg = settings_mgr.snapshot();
    let (cleaned_text, lang_for_entry) = pipeline
        .transcribe_audio_clip(&app, samples_16k, &cfg)
        .await?;
    let final_text = cleaned_text.trim().to_string();
    if final_text.is_empty() {
        return Err("No speech detected when retrying recording".to_string());
    }

    let word_count = final_text.split_whitespace().count();
    let updated = DictationEntry {
        text: final_text,
        word_count,
        model_id: cfg.selected_model_id.clone(),
        model_name: cfg.selected_model_id,
        language: lang_for_entry,
        ..existing
    };

    history.insert(&updated)?;
    pipeline.touch_activity();
    Ok(updated)
}
