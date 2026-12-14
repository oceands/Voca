pub mod audio;
pub mod history;
pub mod models;

use serde::Serialize;
use specta::Type;
use std::fs;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_opener::OpenerExt;
use tauri_specta::Event;

use crate::events::{
    AudioLevelsEvent, DictationCompletedEvent, DownloadProgressEvent, ModelUnloadedEvent,
    NoticesUpdatedEvent, PipelineErrorEvent, PipelineStateEvent, SettingsChangedEvent,
    ShortcutKeyMonitorEvent, ShortcutRecordedEvent, ShortcutRecordingPreviewEvent, StreamTextEvent,
    ThemeChangedEvent,
};
use crate::notices::{AppNotice, NoticeCenter, NoticeCode, NoticeSource};
use crate::platform::{
    overlay,
    permissions::{self, PermissionStatus},
    tray,
    webview::set_macos_dock_visible,
};
use crate::settings::{AppSettings, DictionaryEntry, ModelConfig, SettingsManager};
use crate::shortcut::ShortcutManager;
use crate::text::polish::{self, LlmTestResult};

#[derive(Debug, Clone, Serialize, Type)]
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
#[specta::specta]
pub fn get_app_paths(app: AppHandle, settings_mgr: State<'_, Arc<SettingsManager>>) -> AppPaths {
    let _ = settings_mgr.ensure_dirs();
    AppPaths {
        data_dir: settings_mgr.data_dir().to_string_lossy().to_string(),
        settings_path: settings_mgr.settings_path().to_string_lossy().to_string(),
        dictations_path: settings_mgr.db_path().to_string_lossy().to_string(),
        models_dir: settings_mgr.models_dir().to_string_lossy().to_string(),
        platform: std::env::consts::OS.to_string(),
        version: app.package_info().version.to_string(),
    }
}

#[tauri::command]
#[specta::specta]
pub fn load_settings(
    settings_mgr: State<'_, Arc<SettingsManager>>,
) -> Result<Option<AppSettings>, String> {
    settings_mgr.load_from_disk()
}

#[tauri::command]
#[specta::specta]
pub fn save_settings(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    shortcuts: State<'_, Arc<ShortcutManager>>,
    settings: AppSettings,
) -> Result<(), String> {
    let (prev, next) = settings_mgr.save(settings)?;

    if prev.general.transcribe_shortcut != next.general.transcribe_shortcut {
        shortcuts.set_transcribe_shortcut(next.general.transcribe_shortcut.clone());
    }

    if prev.advanced.launch_on_startup != next.advanced.launch_on_startup {
        let autostart = app.autolaunch();
        if next.advanced.launch_on_startup {
            let _ = autostart.enable();
        } else {
            let _ = autostart.disable();
        }
    }

    if prev.advanced.show_tray != next.advanced.show_tray {
        if let Some(tray_icon) = app.tray_by_id("voca-tray") {
            let _ = tray_icon.set_visible(next.advanced.show_tray);
        }
        if !next.advanced.show_tray {
            set_macos_dock_visible(&app, true);
        }
    }

    if prev.appearance.theme != next.appearance.theme {
        let _ = ThemeChangedEvent(next.appearance.theme.clone()).emit(&app);
    }

    if prev.selected_model_id != next.selected_model_id {
        tray::refresh_tray(&app, None);
    }

    if prev.advanced.overlay_position != next.advanced.overlay_position {
        overlay::show_idle_dock(&app, &next.advanced.overlay_position);
    }

    if prev.advanced.overlay_position != next.advanced.overlay_position
        || prev.general.transcribe_shortcut != next.general.transcribe_shortcut
    {
        let _ = SettingsChangedEvent(next.clone()).emit(&app);
    }

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn update_dictionary(
    settings_mgr: State<'_, Arc<SettingsManager>>,
    entries: Vec<DictionaryEntry>,
) -> Result<AppSettings, String> {
    settings_mgr.update_dictionary(entries)
}

#[tauri::command]
#[specta::specta]
pub fn update_model_config(
    settings_mgr: State<'_, Arc<SettingsManager>>,
    model_id: String,
    config: ModelConfig,
) -> Result<AppSettings, String> {
    settings_mgr.update_model_config(model_id, config)
}

#[tauri::command]
#[specta::specta]
pub fn set_selected_model(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    model_id: String,
) -> Result<AppSettings, String> {
    let (prev, next) = settings_mgr.set_selected_model(model_id)?;
    if prev.selected_model_id != next.selected_model_id {
        tray::refresh_tray(&app, None);
    }
    Ok(next)
}

#[tauri::command]
#[specta::specta]
pub fn set_pill_state(app: AppHandle, visible: bool, position: String) -> Result<(), String> {
    if visible {
        let _ = PipelineStateEvent("listening".to_string()).emit(&app);
        overlay::show_pill(&app, &position, false);
    } else {
        let _ = PipelineStateEvent("idle".to_string()).emit(&app);
        overlay::show_idle_dock(&app, &position);
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn resize_pill_window(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let pos = settings_mgr.snapshot().advanced.overlay_position;
    overlay::resize_pill_dims(&app, true, &pos, width, height, true);
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn start_shortcut_recording(
    app: AppHandle,
    shortcuts: State<'_, Arc<ShortcutManager>>,
) -> Result<(), String> {
    shortcuts.start_recording_shortcut(app)
}

#[tauri::command]
#[specta::specta]
pub fn stop_shortcut_recording(shortcuts: State<'_, Arc<ShortcutManager>>) {
    shortcuts.stop_recording_shortcut();
}

#[tauri::command]
#[specta::specta]
pub fn set_shortcut_dictation_enabled(shortcuts: State<'_, Arc<ShortcutManager>>, enabled: bool) {
    shortcuts.set_dictation_enabled(enabled);
}

#[tauri::command]
#[specta::specta]
pub fn set_shortcut_key_monitor(shortcuts: State<'_, Arc<ShortcutManager>>, enabled: bool) {
    shortcuts.set_key_monitor(enabled);
}

#[tauri::command]
#[specta::specta]
pub fn open_data_dir(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
) -> Result<(), String> {
    settings_mgr.ensure_dirs()?;
    let dir_str = settings_mgr.data_dir().to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn open_models_dir(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
) -> Result<(), String> {
    settings_mgr.ensure_dirs()?;
    let dir_str = settings_mgr.models_dir().to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn open_log_dir(app: AppHandle) -> Result<(), String> {
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let dir_str = log_dir.to_string_lossy().to_string();
    app.opener()
        .open_path(dir_str, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub fn get_notices(notices: State<'_, Arc<NoticeCenter>>) -> Vec<AppNotice> {
    notices.list()
}

#[tauri::command]
#[specta::specta]
pub fn dismiss_notice(
    app: AppHandle,
    notices: State<'_, Arc<NoticeCenter>>,
    source: NoticeSource,
    code: NoticeCode,
) {
    notices.clear_matching(Some(&app), source, code);
}

#[tauri::command]
#[specta::specta]
pub async fn test_llm_connection(
    endpoint: String,
    model: String,
    api_key: String,
) -> LlmTestResult {
    polish::test_connection(&endpoint, &model, &api_key).await
}

#[tauri::command]
#[specta::specta]
pub fn get_permission_status(
    app: AppHandle,
    settings_mgr: State<'_, Arc<SettingsManager>>,
    shortcuts: State<'_, Arc<ShortcutManager>>,
) -> PermissionStatus {
    let status = permissions::get_status();
    #[cfg(target_os = "macos")]
    {
        if status.accessibility == "granted" {
            let shortcut = settings_mgr.snapshot().general.transcribe_shortcut;
            shortcuts.start(app.clone(), shortcut);
        }
    }
    let _ = (&app, &settings_mgr, &shortcuts);
    status
}

#[tauri::command]
#[specta::specta]
pub fn open_accessibility_settings() -> Result<(), String> {
    permissions::open_accessibility_settings()
}

#[tauri::command]
#[specta::specta]
pub async fn request_microphone_permission() -> Result<String, String> {
    tokio::task::spawn_blocking(permissions::request_microphone_permission)
        .await
        .map_err(|e| format!("Microphone permission task failed: {e}"))?
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub status: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub message: String,
}

#[tauri::command]
#[specta::specta]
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
            message:
                "Auto-updater signing key or release repository is not configured in this build."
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

#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> UpdateCheckResult {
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
            message:
                "Auto-updater signing key or release repository is not configured in this build."
                    .to_string(),
        };
    }

    let updater = match app.updater() {
        Ok(updater) => updater,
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
        Ok(Some(update)) => {
            let latest_version = update.version.clone();
            let notes = update.body.clone();
            match update.download_and_install(|_, _| {}, || {}).await {
                Ok(()) => app.restart(),
                Err(err) => UpdateCheckResult {
                    status: "error".to_string(),
                    current_version,
                    latest_version: Some(latest_version),
                    notes,
                    message: format!("Could not download or install the update: {err}"),
                },
            }
        }
        Ok(None) => UpdateCheckResult {
            status: "upToDate".to_string(),
            current_version: current_version.clone(),
            latest_version: None,
            notes: None,
            message: format!("You're already on the latest version (v{current_version})."),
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

pub(crate) fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    use tauri_specta::{collect_commands, collect_events, Builder};

    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            get_app_paths,
            load_settings,
            save_settings,
            update_dictionary,
            update_model_config,
            set_selected_model,
            set_pill_state,
            resize_pill_window,
            start_shortcut_recording,
            stop_shortcut_recording,
            set_shortcut_dictation_enabled,
            set_shortcut_key_monitor,
            open_data_dir,
            open_models_dir,
            open_log_dir,
            get_notices,
            dismiss_notice,
            test_llm_connection,
            get_permission_status,
            open_accessibility_settings,
            request_microphone_permission,
            check_for_updates,
            install_update,
            audio::list_audio_devices,
            audio::start_recording,
            audio::stop_and_transcribe,
            audio::cancel_recording,
            audio::play_test_chime,
            audio::start_mic_monitor,
            audio::stop_mic_monitor,
            models::get_model_catalog,
            models::probe_compute_devices,
            models::list_installed_models,
            models::list_partial_models,
            models::download_model,
            models::cancel_model_download,
            models::delete_model_files,
            models::unload_active_model,
            history::load_dictations,
            history::save_dictation,
            history::delete_dictation,
            history::clear_dictations,
            history::play_dictation_audio,
            history::retry_dictation,
        ])
        .events(collect_events![
            PipelineStateEvent,
            PipelineErrorEvent,
            AudioLevelsEvent,
            StreamTextEvent,
            DictationCompletedEvent,
            DownloadProgressEvent,
            NoticesUpdatedEvent,
            ThemeChangedEvent,
            SettingsChangedEvent,
            ModelUnloadedEvent,
            ShortcutRecordingPreviewEvent,
            ShortcutRecordedEvent,
            ShortcutKeyMonitorEvent,
        ])
}

#[cfg(any(debug_assertions, test))]
pub(crate) fn export_typescript_bindings(
    builder: &tauri_specta::Builder<tauri::Wry>,
) -> Result<(), String> {
    use specta_typescript::{BigIntExportBehavior, Typescript};

    let bindings_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts");
    builder
        .export(
            Typescript::default()
                .header("// @ts-nocheck\n")
                .bigint(BigIntExportBehavior::Number),
            bindings_path,
        )
        .map_err(|e| format!("Failed exporting TypeScript bindings: {e}"))
}
