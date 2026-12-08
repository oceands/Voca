use std::fs;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

use crate::downloader::{
    all_models, download_model_files, ensure_silero_vad, is_model_installed,
    list_partial_models as scan_partial_models, model_spec, DownloadHandle,
};
use crate::notices::NoticeSource;
use crate::VocaState;

#[tauri::command]
pub fn list_installed_models(state: State<'_, VocaState>) -> Result<Vec<String>, String> {
    state.ensure_dirs()?;
    let models_dir = state.models_dir();
    let mut ids: Vec<String> = all_models()
        .iter()
        .filter(|spec| is_model_installed(&models_dir, &spec.id))
        .map(|spec| spec.id.clone())
        .collect();

    if let Ok(entries) = fs::read_dir(&models_dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name != "vad"
                    && !ids.iter().any(|existing| existing == name)
                    && is_model_installed(&models_dir, name)
                {
                    ids.push(name.to_string());
                }
            }
        }
    }
    Ok(ids)
}

#[tauri::command]
pub fn list_partial_models(state: State<'_, VocaState>) -> Result<Vec<String>, String> {
    state.ensure_dirs()?;
    Ok(scan_partial_models(&state.models_dir()))
}

#[tauri::command]
pub async fn download_model(
    app: AppHandle,
    state: State<'_, VocaState>,
    model_id: String,
) -> Result<(), String> {
    state.ensure_dirs()?;
    let _spec = model_spec(&model_id)
        .ok_or_else(|| format!("Model '{model_id}' is not registered in models-registry.json."))?;

    let handle = DownloadHandle::new();
    {
        let mut downloads = state.active_downloads.lock().map_err(|e| e.to_string())?;
        if downloads.contains_key(&model_id) {
            return Ok(());
        }
        downloads.insert(model_id.clone(), handle.clone());
    }

    let models_dir = state.models_dir();
    let res = download_model_files(&app, &model_id, &models_dir, Arc::clone(&handle.cancel)).await;

    if let Ok(mut downloads) = state.active_downloads.lock() {
        downloads.remove(&model_id);
    }
    handle.done.notify_waiters();

    if res.is_ok() {
        state.notices.clear(Some(&app), NoticeSource::Model);
        let _ = ensure_silero_vad(&app, &models_dir).await;
        crate::tray::refresh_tray(&app, None);
    }

    res
}

#[tauri::command]
pub fn cancel_model_download(state: State<'_, VocaState>, model_id: String) -> Result<(), String> {
    let downloads = state.active_downloads.lock().map_err(|e| e.to_string())?;
    if let Some(handle) = downloads.get(&model_id) {
        handle.cancel.cancel();
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_model_files(
    app: AppHandle,
    state: State<'_, VocaState>,
    model_id: String,
) -> Result<(), String> {
    state.ensure_dirs()?;

    let in_flight = state
        .active_downloads
        .lock()
        .ok()
        .and_then(|downloads| downloads.get(&model_id).cloned());
    if let Some(handle) = in_flight {
        handle.cancel.cancel();
        let _ = tokio::time::timeout(Duration::from_secs(3), handle.done.notified()).await;
    }

    if state.engine.unload_if_loaded(&model_id) {
        let _ = app.emit("voca://model-unloaded", ());
    }

    let target = state.models_dir().join(&model_id);
    if target.exists() {
        if target.is_dir() {
            fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(&target).map_err(|e| e.to_string())?;
        }
    }
    crate::tray::refresh_tray(&app, None);
    Ok(())
}

#[tauri::command]
pub fn unload_active_model(app: AppHandle, state: State<'_, VocaState>) -> Result<(), String> {
    state.engine.unload_all();
    let _ = app.emit("voca://model-unloaded", ());
    Ok(())
}
