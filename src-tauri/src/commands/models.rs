use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::catalog::{catalog, CatalogRoot};
use crate::engine::DeviceInfo;
use crate::events::ModelUnloadedEvent;
use crate::managers::{ModelManager, TranscriptionManager};
use crate::notices::{AppNotice, NoticeCenter, NoticeCode, NoticeLevel, NoticeSource};
use crate::platform::tray;

#[tauri::command]
#[specta::specta]
pub fn get_model_catalog() -> CatalogRoot {
    catalog().clone()
}

#[tauri::command]
#[specta::specta]
pub async fn probe_compute_devices(
    transcription: State<'_, Arc<TranscriptionManager>>,
) -> Result<Vec<DeviceInfo>, String> {
    let mgr = Arc::clone(&transcription);
    tokio::task::spawn_blocking(move || mgr.probe_devices())
        .await
        .map_err(|e| format!("Hardware probe task failed: {e}"))?
}

#[tauri::command]
#[specta::specta]
pub fn list_installed_models(models: State<'_, Arc<ModelManager>>) -> Result<Vec<String>, String> {
    models.list_installed()
}

#[tauri::command]
#[specta::specta]
pub fn list_partial_models(models: State<'_, Arc<ModelManager>>) -> Result<Vec<String>, String> {
    models.list_partial()
}

#[tauri::command]
#[specta::specta]
pub async fn download_model(
    app: AppHandle,
    models: State<'_, Arc<ModelManager>>,
    notices: State<'_, Arc<NoticeCenter>>,
    model_id: String,
) -> Result<(), String> {
    let res = models.download(&app, &model_id).await;
    match &res {
        Ok(()) => {
            notices.clear(Some(&app), NoticeSource::Model);
            tray::refresh_tray(&app, None);
        }
        Err(err) => {
            if !err.to_lowercase().contains("cancelled") {
                notices.set(
                    Some(&app),
                    AppNotice::new(
                        NoticeCode::DownloadFailed,
                        NoticeLevel::Error,
                        NoticeSource::Model,
                        Some(err.clone()),
                    ),
                );
            }
        }
    }
    res
}

#[tauri::command]
#[specta::specta]
pub fn cancel_model_download(
    models: State<'_, Arc<ModelManager>>,
    model_id: String,
) -> Result<(), String> {
    models.cancel_download(&model_id);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn delete_model_files(
    app: AppHandle,
    models: State<'_, Arc<ModelManager>>,
    transcription: State<'_, Arc<TranscriptionManager>>,
    model_id: String,
) -> Result<(), String> {
    if transcription.unload_if_loaded(&model_id) {
        let _ = ModelUnloadedEvent(Some(model_id.clone())).emit(&app);
    }
    models.delete_files(&model_id).await?;
    tray::refresh_tray(&app, None);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn unload_active_model(
    app: AppHandle,
    transcription: State<'_, Arc<TranscriptionManager>>,
) -> Result<(), String> {
    let prev = transcription.unload_all();
    let _ = ModelUnloadedEvent(prev).emit(&app);
    Ok(())
}
