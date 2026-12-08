pub mod audio;
pub mod history;
pub mod models;

use serde::Serialize;
use std::fs;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_opener::OpenerExt;

use crate::notices::{AppNotice, NoticeCode, NoticeSource};
use crate::settings::AppSettings;
use crate::{overlay, tray, VocaState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPaths {
    pub data_dir: String,
    pub settings_path: String,
    pub dictations_path: String,
    pub models_dir: String,
    pub platform: String,
    pub version: String,
}

#[tauri::command]
pub fn get_app_paths(app: AppHandle, state: State<'_, VocaState>) -> AppPaths {
    let _ = state.ensure_dirs();
    AppPaths {
        data_dir: state.data_dir.to_string_lossy().to_string(),
        settings_path: state.settings_path().to_string_lossy().to_string(),
        dictations_path: state.db_path().to_string_lossy().to_string(),
        models_dir: state.models_dir().to_string_lossy().to_string(),
        platform: std::env::consts::OS.to_string(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
pub fn load_settings(state: State<'_, VocaState>) -> Result<Option<AppSettings>, String> {
    let _guard = state.io_lock.lock().map_err(|e| e.to_string())?;
    state.ensure_dirs()?;
    let path = state.settings_path();
    if !path.is_file() {
        return Ok(None);
    }
    Ok(AppSettings::load_from_path(&path))
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, VocaState>,
    mut settings: AppSettings,
) -> Result<(), String> {
    let prev = state.current_settings();
    settings.migrate_legacy_custom_words();
    if !settings.dictionary.is_empty() {
        settings.general.custom_words.clear();
    }

    {
        let _guard = state.io_lock.lock().map_err(|e| e.to_string())?;
        state.ensure_dirs()?;
        settings.save_to_path(&state.settings_path())?;
    }

    if let Ok(mut guard) = state.settings.write() {
        *guard = settings.clone();
    }

    if prev.general.transcribe_shortcut != settings.general.transcribe_shortcut {
        state
            .shortcuts
            .set_transcribe_shortcut(settings.general.transcribe_shortcut.clone());
    }

    if prev.advanced.launch_on_startup != settings.advanced.launch_on_startup {
        let autostart = app.autolaunch();
        if settings.advanced.launch_on_startup {
            let _ = autostart.enable();
        } else {
            let _ = autostart.disable();
        }
    }

    if prev.advanced.show_tray != settings.advanced.show_tray {
        if let Some(tray_icon) = app.tray_by_id("voca-tray") {
            let _ = tray_icon.set_visible(settings.advanced.show_tray);
        }
        if !settings.advanced.show_tray {
            crate::set_macos_dock_visible(&app, true);
        }
    }

    if prev.appearance.theme != settings.appearance.theme {
        let _ = app.emit("voca://theme-changed", settings.appearance.theme.clone());
    }

    if prev.selected_model_id != settings.selected_model_id {
        tray::refresh_tray(&app, None);
    }

    Ok(())
}

#[tauri::command]
pub fn set_pill_state(app: AppHandle, visible: bool, position: String) -> Result<(), String> {
    if visible {
        overlay::show_pill(&app, &position, false);
    } else {
        overlay::hide_pill_now(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn resize_pill_window(
    app: AppHandle,
    state: State<'_, VocaState>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let pos = state.current_settings().advanced.overlay_position;
    overlay::resize_pill_dims(&app, true, &pos, width, height, true);
    Ok(())
}

#[tauri::command]
pub fn start_shortcut_recording(app: AppHandle, state: State<'_, VocaState>) -> Result<(), String> {
    state.shortcuts.start_recording_shortcut(app)
}

#[tauri::command]
pub fn stop_shortcut_recording(state: State<'_, VocaState>) {
    state.shortcuts.stop_recording_shortcut();
}

#[tauri::command]
pub fn open_data_dir(app: AppHandle, state: State<'_, VocaState>) -> Result<(), String> {
    state.ensure_dirs()?;
    let dir_str = state.data_dir.to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_models_dir(app: AppHandle, state: State<'_, VocaState>) -> Result<(), String> {
    state.ensure_dirs()?;
    let dir_str = state.models_dir().to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_log_dir(app: AppHandle) -> Result<(), String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let dir_str = log_dir.to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_notices(state: State<'_, VocaState>) -> Vec<AppNotice> {
    state.notices.list()
}

#[tauri::command]
pub fn dismiss_notice(
    app: AppHandle,
    state: State<'_, VocaState>,
    source: NoticeSource,
    code: NoticeCode,
) {
    state.notices.clear_matching(Some(&app), source, code);
}

#[tauri::command]
pub async fn test_llm_connection(
    endpoint: String,
    model: String,
    api_key: String,
) -> crate::post_process::LlmTestResult {
    crate::post_process::test_connection(&endpoint, &model, &api_key).await
}

#[tauri::command]
pub fn get_permission_status(
    app: AppHandle,
    state: State<'_, VocaState>,
) -> crate::permissions::PermissionStatus {
    let status = crate::permissions::get_status();
    #[cfg(target_os = "macos")]
    {
        if status.accessibility == "granted" {
            let shortcut = state.current_settings().general.transcribe_shortcut;
            state.shortcuts.start(app, shortcut);
        }
    }
    let _ = (&app, &state);
    status
}

#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    crate::permissions::open_accessibility_settings()
}

#[tauri::command]
pub async fn request_microphone_permission() -> Result<String, String> {
    tokio::task::spawn_blocking(crate::permissions::request_microphone_permission)
        .await
        .map_err(|e| format!("Microphone permission task failed: {e}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub status: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub message: String,
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> UpdateCheckResult {
    use tauri_plugin_updater::UpdaterExt;

    let current_version = app.package_info().version.to_string();
    let updater_cfg = app.config().plugins.0.get("updater");
    let pubkey = updater_cfg
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");
    let endpoint_is_placeholder = updater_cfg
        .and_then(|v| v.get("endpoints"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|u| u.as_str())
                .all(|u| u.contains("/OWNER/"))
        })
        .unwrap_or(true);

    if pubkey.is_empty() || endpoint_is_placeholder {
        return UpdateCheckResult {
            status: "unconfigured".to_string(),
            current_version,
            latest_version: None,
            notes: None,
            message: "Auto-updater signing key or release repository is not configured in this build."
                .to_string(),
        };
    }

    let updater = match app.updater() {
        Ok(u) => u,
        Err(err) => {
            return UpdateCheckResult {
                status: "error".to_string(),
                current_version,
                latest_version: None,
                notes: None,
                message: format!("Updater initialization error: {err}"),
            };
        }
    };

    match updater.check().await {
        Ok(Some(update)) => UpdateCheckResult {
            status: "available".to_string(),
            current_version,
            latest_version: Some(update.version.clone()),
            notes: update.body.clone(),
            message: format!("Voca v{} is available.", update.version),
        },
        Ok(None) => UpdateCheckResult {
            status: "upToDate".to_string(),
            current_version: current_version.clone(),
            latest_version: None,
            notes: None,
            message: format!("You're on the latest version (v{current_version})."),
        },
        Err(err) => UpdateCheckResult {
            status: "error".to_string(),
            current_version,
            latest_version: None,
            notes: None,
            message: format!("Could not reach update feed: {err}"),
        },
    }
}
