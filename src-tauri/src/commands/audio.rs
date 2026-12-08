use tauri::State;

use crate::audio;
use crate::history::DictationEntry;
use crate::VocaState;

#[tauri::command]
pub async fn list_audio_devices() -> Vec<String> {
    tokio::task::spawn_blocking(audio::list_audio_devices)
        .await
        .unwrap_or_else(|_| vec!["System Default Microphone".to_string()])
}

#[tauri::command]
pub async fn start_recording(state: State<'_, VocaState>) -> Result<(), String> {
    state.coordinator.manual_start().await
}

#[tauri::command]
pub async fn stop_and_transcribe(
    state: State<'_, VocaState>,
) -> Result<Option<DictationEntry>, String> {
    state.coordinator.manual_stop().await
}

#[tauri::command]
pub fn cancel_recording(state: State<'_, VocaState>) {
    state.coordinator.cancel();
}

#[tauri::command]
pub fn play_test_chime(kind: String, volume: f32) {
    audio::play_chime(&kind, volume);
}
