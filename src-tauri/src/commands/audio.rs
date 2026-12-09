use std::sync::Arc;
use tauri::State;

use crate::audio;
use crate::managers::history::DictationEntry;
use crate::pipeline::DictationCoordinator;

#[tauri::command]
#[specta::specta]
pub async fn list_audio_devices() -> Vec<String> {
    tokio::task::spawn_blocking(audio::list_audio_devices)
        .await
        .unwrap_or_else(|_| vec!["System Default Microphone".to_string()])
}

#[tauri::command]
#[specta::specta]
pub async fn start_recording(
    coordinator: State<'_, Arc<DictationCoordinator>>,
) -> Result<(), String> {
    coordinator.manual_start().await
}

#[tauri::command]
#[specta::specta]
pub async fn stop_and_transcribe(
    coordinator: State<'_, Arc<DictationCoordinator>>,
) -> Result<Option<DictationEntry>, String> {
    coordinator.manual_stop().await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_recording(coordinator: State<'_, Arc<DictationCoordinator>>) {
    coordinator.cancel();
}

#[tauri::command]
#[specta::specta]
pub fn play_test_chime(kind: String, volume: f32) {
    audio::play_chime(&kind, volume);
}
