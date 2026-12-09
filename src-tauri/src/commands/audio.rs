use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::audio;
use crate::managers::{AudioManager, DictationEntry};
use crate::pipeline::DictationCoordinator;
use crate::settings::SettingsManager;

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

#[tauri::command]
#[specta::specta]
pub async fn start_mic_monitor(
    app: AppHandle,
    audio_mgr: State<'_, Arc<AudioManager>>,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    device: Option<String>,
) -> Result<(), String> {
    let target_device = device
        .filter(|d| !d.trim().is_empty())
        .or_else(|| Some(settings_mgr.snapshot().advanced.mic_device));
    let audio_arc = Arc::clone(audio_mgr.inner());
    tokio::task::spawn_blocking(move || audio_arc.start_mic_monitor(app, target_device))
        .await
        .map_err(|e| format!("Mic monitor task failed: {e}"))?
}

#[tauri::command]
#[specta::specta]
pub async fn stop_mic_monitor(audio_mgr: State<'_, Arc<AudioManager>>) -> Result<(), String> {
    let audio_arc = Arc::clone(audio_mgr.inner());
    let _ = tokio::task::spawn_blocking(move || audio_arc.stop_mic_monitor()).await;
    Ok(())
}
