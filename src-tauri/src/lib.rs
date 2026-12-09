mod audio;
mod catalog;
mod cli;
mod commands;
pub mod engine;
mod events;
mod managers;
mod notices;
mod paste;
mod pipeline;
mod platform;
mod settings;
mod shortcut;
mod text;

use std::path::PathBuf;
use std::sync::Arc;
use tauri::{Manager, WindowEvent};

use cli::CliArgs;
use managers::{AudioManager, HistoryManager, ModelManager, TranscriptionManager};
use notices::{AppNotice, NoticeCenter, NoticeCode, NoticeLevel, NoticeSource};
use pipeline::{spawn_idle_unload_watcher, DictationCoordinator, DictationPipeline};
use platform::{overlay, tray, webview};
use settings::SettingsManager;
use shortcut::ShortcutManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let cli = CliArgs::parse_from_env();
    let specta = commands::specta_builder();

    #[cfg(debug_assertions)]
    if let Err(err) = commands::export_typescript_bindings(&specta) {
        eprintln!("Warning: {err}");
    }

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut builder = tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(cli.log_level_filter())
                .max_file_size(500_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            webview::set_macos_dock_visible(app, true);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--start-hidden"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build());

    #[cfg(target_os = "macos")]
    {
        builder = builder.plugin(tauri_nspanel::init());
    }

    let cli_setup = cli.clone();
    let app = builder
        .invoke_handler(specta.invoke_handler())
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let app_handle = window.app_handle();
                    let settings_mgr = app_handle.state::<Arc<SettingsManager>>();
                    if settings_mgr.snapshot().advanced.show_tray {
                        api.prevent_close();
                        let _ = window.hide();
                        webview::set_macos_dock_visible(app_handle, false);
                    }
                }
            }
        })
        .setup(move |app| {
            specta.mount_events(app);
            let _ = transcribe_cpp::init_backends_with(
                None::<&PathBuf>,
                transcribe_cpp::BackendMask::for_backend(transcribe_cpp::Backend::Cpu),
            );

            let data_dir = app.path().app_data_dir().unwrap_or_else(|_| {
                dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("Voca")
            });
            let (settings_mgr_raw, salvaged) = SettingsManager::new(data_dir.clone());
            let initial_settings = settings_mgr_raw.snapshot();
            let settings_mgr = Arc::new(settings_mgr_raw);
            let model_mgr = Arc::new(ModelManager::new(settings_mgr.models_dir()));
            let history_mgr =
                Arc::new(HistoryManager::open(&data_dir).map_err(std::io::Error::other)?);
            let audio_mgr = Arc::new(AudioManager::new());
            if let Ok(res_dir) = app.path().resource_dir() {
                for candidate in [
                    res_dir
                        .join("resources")
                        .join("models")
                        .join("silero-vad-v6.2-F32.gguf"),
                    res_dir.join("models").join("silero-vad-v6.2-F32.gguf"),
                ] {
                    if candidate.is_file() {
                        audio_mgr.set_bundled_vad_path(candidate);
                        break;
                    }
                }
            }

            let notices = Arc::new(NoticeCenter::new());
            if salvaged {
                notices.set(
                    None,
                    AppNotice::new(
                        NoticeCode::SettingsRecovered,
                        NoticeLevel::Warning,
                        NoticeSource::Settings,
                        None,
                    ),
                );
            }

            let transcription_mgr = Arc::new(TranscriptionManager::new());
            let shortcut_mgr = Arc::new(ShortcutManager::new());
            let pipeline = Arc::new(DictationPipeline::new());
            let coordinator = Arc::new(DictationCoordinator::new());

            app.manage(settings_mgr);
            app.manage(audio_mgr);
            app.manage(model_mgr);
            app.manage(transcription_mgr);
            app.manage(history_mgr);
            app.manage(notices);
            app.manage(Arc::clone(&shortcut_mgr));
            app.manage(pipeline);
            app.manage(Arc::clone(&coordinator));

            log::info!(
                "Voca starting (model={}, shortcut={}, behavior={}, data_dir={})",
                initial_settings.selected_model_id,
                initial_settings.general.transcribe_shortcut,
                initial_settings.general.shortcut_behavior,
                data_dir.display()
            );

            coordinator.start(app.handle().clone());

            #[cfg(target_os = "macos")]
            let start_shortcuts = handy_keys::check_accessibility();
            #[cfg(not(target_os = "macos"))]
            let start_shortcuts = true;
            if start_shortcuts {
                shortcut_mgr.start(
                    app.handle().clone(),
                    initial_settings.general.transcribe_shortcut.clone(),
                );
                if !initial_settings.onboarding_completed && initial_settings.onboarding_step < 4 {
                    shortcut_mgr.set_dictation_enabled(false);
                }
            } else {
                log::warn!("Accessibility permission pending; deferring global shortcut startup");
            }
            spawn_idle_unload_watcher(app.handle().clone());

            let start_hidden = cli_setup.effective_start_hidden(&initial_settings);
            let show_tray = cli_setup.effective_show_tray(&initial_settings);
            if let Some(main_win) = app.get_webview_window("main") {
                webview::configure_main_window(&main_win);
                if let Some(icon) = app.default_window_icon().cloned() {
                    let _ = main_win.set_icon(icon);
                }
                if start_hidden {
                    let _ = main_win.hide();
                    if show_tray {
                        webview::set_macos_dock_visible(app.handle(), false);
                    }
                } else {
                    webview::set_macos_dock_visible(app.handle(), true);
                    let _ = main_win.unminimize();
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
            }
            if let Some(pill_win) = app.get_webview_window("pill") {
                overlay::init_pill_window(&pill_win);
                let pill_allowed_on_start =
                    initial_settings.onboarding_completed || initial_settings.onboarding_step >= 4;
                if pill_allowed_on_start && initial_settings.advanced.overlay_position != "hidden" {
                    overlay::show_idle_dock(
                        app.handle(),
                        &initial_settings.advanced.overlay_position,
                    );
                }
            }
            tray::setup_tray(app.handle(), show_tray)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Voca");

    let startup_data_dir = app.path().app_data_dir().unwrap_or_else(|_| {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Voca")
    });
    let startup_cfg =
        settings::AppSettings::load_from_path(&startup_data_dir.join("settings.json"))
            .unwrap_or_default();
    webview::apply_startup_activation_policy(
        &app,
        cli.effective_start_hidden(&startup_cfg),
        cli.effective_show_tray(&startup_cfg),
    );
    app.run(|_app_handle, _event| {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_bindings_to_frontend() {
        let builder = commands::specta_builder();
        commands::export_typescript_bindings(&builder).expect("TypeScript bindings export failed");
    }
}
