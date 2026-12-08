use std::path::Path;
use tauri::{AppHandle, State};

use crate::audio;
use crate::history::DictationEntry;
use crate::{transcribe_audio_clip, VocaState};

#[tauri::command]
pub fn load_dictations(
    state: State<'_, VocaState>,
    limit: Option<usize>,
    before_created_at: Option<String>,
) -> Result<Vec<DictationEntry>, String> {
    state
        .history
        .list(limit, before_created_at.as_deref())
}

#[tauri::command]
pub fn save_dictation(
    state: State<'_, VocaState>,
    entry: DictationEntry,
) -> Result<Vec<DictationEntry>, String> {
    state.history.insert(&entry)?;
    state.history.list(None, None)
}

#[tauri::command]
pub fn delete_dictation(
    state: State<'_, VocaState>,
    id: String,
) -> Result<Vec<DictationEntry>, String> {
    state.history.delete(&id)?;
    state.history.list(None, None)
}

#[tauri::command]
pub fn clear_dictations(state: State<'_, VocaState>) -> Result<(), String> {
    state.history.clear()
}

#[tauri::command]
pub fn play_dictation_audio(
    state: State<'_, VocaState>,
    audio_file: String,
    volume: Option<f32>,
) -> Result<(), String> {
    let file_name = Path::new(&audio_file)
        .file_name()
        .ok_or_else(|| "Invalid audio file name".to_string())?;
    let target = state.history.data_dir().join("recordings").join(file_name);
    let vol = volume.unwrap_or_else(|| state.current_settings().advanced.audio_feedback_volume);
    audio::play_wav_file(&target, vol.max(0.5))
}

#[tauri::command]
pub async fn retry_dictation(
    app: AppHandle,
    state: State<'_, VocaState>,
    id: String,
) -> Result<DictationEntry, String> {
    let existing = state
        .history
        .get(&id)?
        .ok_or_else(|| format!("Dictation '{id}' not found"))?;
    let rel_audio = existing
        .audio_file
        .clone()
        .ok_or_else(|| "No saved audio recording for this dictation".to_string())?;

    let file_name = Path::new(&rel_audio)
        .file_name()
        .ok_or_else(|| "Invalid audio file name".to_string())?;
    let wav_path = state.history.data_dir().join("recordings").join(file_name);
    if !wav_path.is_file() {
        return Err("Saved audio recording file is missing on disk".to_string());
    }

    let wav_path_clone = wav_path.clone();
    let samples_16k = tokio::task::spawn_blocking(move || audio::load_wav_16k(&wav_path_clone))
        .await
        .map_err(|e| format!("Failed to read WAV task: {e}"))??;

    let cfg = state.current_settings();
    let (cleaned_text, lang_for_entry) = transcribe_audio_clip(&app, samples_16k, &cfg).await?;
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

    state.history.insert(&updated)?;
    state.touch_activity();
    Ok(updated)
}
