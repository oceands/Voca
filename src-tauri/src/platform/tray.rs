use std::sync::{Arc, Mutex, PoisonError};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::events::SettingsChangedEvent;
use crate::managers::{HistoryManager, ModelManager};
use crate::notices::{NoticeCenter, NoticeCode, NoticeLevel};
use crate::pipeline::DictationCoordinator;
use crate::platform::webview::set_macos_dock_visible;
use crate::settings::SettingsManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayVisualState {
    Idle,
    Recording,
    Transcribing,
    Warning,
}

static CURRENT_ACTIVITY_STATE: Mutex<Option<TrayVisualState>> = Mutex::new(None);

fn state_colors(state: TrayVisualState, light_surface: bool) -> ([u8; 3], Option<[u8; 3]>) {
    match state {
        TrayVisualState::Idle => {
            let idle_rgb = if light_surface {
                [24, 27, 34]
            } else {
                [248, 249, 250]
            };
            (idle_rgb, None)
        }
        TrayVisualState::Recording => ([255, 77, 121], Some([255, 77, 121])),
        TrayVisualState::Transcribing => ([0, 212, 180], None),
        TrayVisualState::Warning => ([245, 158, 11], Some([239, 68, 68])),
    }
}

fn is_light_taskbar() -> bool {
    #[cfg(windows)]
    {
        use windows::core::w;
        use windows::Win32::Foundation::ERROR_SUCCESS;
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

        let mut value: u32 = 0;
        let mut size: u32 = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("SystemUsesLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut value as *mut u32).cast()),
                Some(&mut size),
            )
        };
        status == ERROR_SUCCESS && value == 1
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn render_tray_icon_rgba(state: TrayVisualState, light_surface: bool) -> Vec<u8> {
    const SIZE: usize = 32;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let (primary, badge) = state_colors(state, light_surface);

    let put_pixel = |buf: &mut [u8], x: usize, y: usize, color: [u8; 3], alpha: f32| {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 0 {
            return;
        }
        let idx = (y * SIZE + x) * 4;
        if a >= buf[idx + 3] {
            buf[idx] = color[0];
            buf[idx + 1] = color[1];
            buf[idx + 2] = color[2];
            buf[idx + 3] = a;
        }
    };

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut covered = 0usize;
            for sy in 0..3 {
                for sx in 0..3 {
                    let fx = (x as f32 + (sx as f32 + 0.5) / 3.0) * (24.0 / SIZE as f32);
                    let fy = (y as f32 + (sy as f32 + 0.5) / 3.0) * (24.0 / SIZE as f32);

                    let dx = fx - 12.0;
                    let dy = fy - 12.0;
                    let r = (dx * dx + dy * dy).sqrt();
                    let outer = r <= 10.6;
                    let star_dx = dx.abs() / 6.9;
                    let star_dy = dy.abs() / 6.9;
                    let in_star = (star_dx.sqrt() + star_dy.sqrt()) <= 1.0 && r <= 7.2;
                    let center_dot = r <= 1.65;

                    if (outer && !in_star) || center_dot {
                        covered += 1;
                    }
                }
            }
            if covered > 0 {
                let alpha = covered as f32 / 9.0;
                put_pixel(&mut rgba, x, y, primary, alpha);
            }

            if let Some(badge_color) = badge {
                let bdx = x as f32 + 0.5 - 25.5;
                let bdy = y as f32 + 0.5 - 25.5;
                let dist = (bdx * bdx + bdy * bdy).sqrt();
                if dist <= 5.2 {
                    let cov = ((5.2 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
                    let idx = (y * SIZE + x) * 4;
                    if dist <= 3.7 {
                        rgba[idx] = badge_color[0];
                        rgba[idx + 1] = badge_color[1];
                        rgba[idx + 2] = badge_color[2];
                        rgba[idx + 3] = 255;
                    } else if cov > 0 {
                        rgba[idx] = 11;
                        rgba[idx + 1] = 12;
                        rgba[idx + 2] = 15;
                        rgba[idx + 3] = cov;
                    }
                }
            }
        }
    }

    rgba
}

fn resolve_state_from_notices(
    activity: Option<TrayVisualState>,
    has_warning_or_error: bool,
) -> TrayVisualState {
    if let Some(active) = activity {
        if matches!(
            active,
            TrayVisualState::Recording | TrayVisualState::Transcribing
        ) {
            return active;
        }
    }
    if has_warning_or_error {
        TrayVisualState::Warning
    } else {
        TrayVisualState::Idle
    }
}

fn resolve_visual_state(
    override_state: Option<TrayVisualState>,
    has_warning_or_error: bool,
) -> TrayVisualState {
    let activity = {
        let mut guard = CURRENT_ACTIVITY_STATE
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(explicit) = override_state {
            *guard = match explicit {
                TrayVisualState::Idle => None,
                other => Some(other),
            };
        }
        *guard
    };

    resolve_state_from_notices(activity, has_warning_or_error)
}

fn notice_short_label(code: NoticeCode) -> &'static str {
    match code {
        NoticeCode::MicrophoneSilent => "Microphone silent",
        NoticeCode::MicrophoneUnavailable => "Microphone unavailable",
        NoticeCode::MicPermissionDenied => "Mic permission required",
        NoticeCode::ModelMissing => "Model not downloaded",
        NoticeCode::ModelLoadFailed => "Model load error",
        NoticeCode::TranscriptionFailed => "Transcription error",
        NoticeCode::PasteBlockedByAdmin => "Saved in History (elevated target app)",
        NoticeCode::PasteFallbackClipboard => "Copied to clipboard",
        NoticeCode::ShortcutRegistrationFailed => "Global shortcut unavailable",
        NoticeCode::PermissionRequired => "Permissions needed",
        NoticeCode::SettingsRecovered => "Settings recovered",
        NoticeCode::DownloadFailed => "Download failed",
        NoticeCode::PolishFallback => "AI polish fallback used",
        NoticeCode::EngineCrash => "Worker process restarted",
    }
}

struct TraySnapshot {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    visual: TrayVisualState,
    status_text: String,
    toggle_label: &'static str,
    copy_last_enabled: bool,
    installed_model_ids: Vec<String>,
    selected_model_id: String,
    rgba_icon: Vec<u8>,
}

fn collect_tray_snapshot(app: &AppHandle, override_state: Option<TrayVisualState>) -> TraySnapshot {
    let settings_mgr = app.state::<Arc<SettingsManager>>();
    let notices_center = app.state::<Arc<NoticeCenter>>();
    let history_mgr = app.state::<Arc<HistoryManager>>();
    let model_mgr = app.state::<Arc<ModelManager>>();

    let cfg = settings_mgr.snapshot();
    let notices = notices_center.list();
    let has_warning_or_error = notices
        .iter()
        .any(|n| matches!(n.level, NoticeLevel::Error | NoticeLevel::Warning));

    let visual = resolve_visual_state(override_state, has_warning_or_error);

    let status_text = if let Some(first_notice) = notices.first() {
        format!("Warning: {}", notice_short_label(first_notice.code))
    } else {
        match visual {
            TrayVisualState::Recording => "Voca — Recording…".to_string(),
            TrayVisualState::Transcribing => "Voca — Transcribing…".to_string(),
            TrayVisualState::Warning => "Voca — Attention needed".to_string(),
            TrayVisualState::Idle => format!("Voca — Ready ({})", cfg.selected_model_id),
        }
    };

    let toggle_label = if matches!(visual, TrayVisualState::Recording) {
        "Stop Dictation"
    } else {
        "Start Dictation"
    };

    let copy_last_enabled = history_mgr
        .list(Some(1), Some(0))
        .unwrap_or_default()
        .into_iter()
        .any(|e| {
            let trimmed = e.text.trim();
            !trimmed.is_empty() && !trimmed.starts_with("[Transcription failed")
        });

    let installed_model_ids = model_mgr.list_installed().unwrap_or_default();
    let rgba_icon = render_tray_icon_rgba(visual, is_light_taskbar());

    TraySnapshot {
        visual,
        status_text,
        toggle_label,
        copy_last_enabled,
        installed_model_ids,
        selected_model_id: cfg.selected_model_id,
        rgba_icon,
    }
}

fn build_tray_menu(app: &AppHandle, snap: &TraySnapshot) -> tauri::Result<Menu<tauri::Wry>> {
    let status_item = MenuItem::with_id(app, "status", &snap.status_text, false, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let toggle_item = MenuItem::with_id(app, "toggle", snap.toggle_label, true, None::<&str>)?;
    let copy_last_item = MenuItem::with_id(
        app,
        "copy-last",
        "Copy Last Transcript",
        snap.copy_last_enabled,
        None::<&str>,
    )?;

    let mut submenu_builder = SubmenuBuilder::with_id(app, "active-model", "Active Model");
    for model_id in &snap.installed_model_ids {
        let checked = *model_id == snap.selected_model_id;
        let item = CheckMenuItem::with_id(
            app,
            format!("model::{model_id}"),
            model_id,
            true,
            checked,
            None::<&str>,
        )?;
        submenu_builder = submenu_builder.item(&item);
    }
    let models_submenu = submenu_builder.build()?;

    let sep2 = PredefinedMenuItem::separator(app)?;
    let show_item = MenuItem::with_id(app, "show", "Show Voca", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit Voca", true, None::<&str>)?;

    Menu::with_items(
        app,
        &[
            &status_item,
            &sep1,
            &toggle_item,
            &copy_last_item,
            &models_submenu,
            &sep2,
            &show_item,
            &quit_item,
        ],
    )
}

fn handle_tray_menu_event(app: &AppHandle, id: &str) {
    match id {
        "show" => {
            set_macos_dock_visible(app, true);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }
        "toggle" => {
            app.state::<Arc<DictationCoordinator>>().toggle();
        }
        "copy-last" => {
            let history_mgr = app.state::<Arc<HistoryManager>>();
            if let Ok(entries) = history_mgr.list(Some(10), Some(0)) {
                if let Some(entry) = entries.into_iter().find(|e| {
                    let trimmed = e.text.trim();
                    !trimmed.is_empty() && !trimmed.starts_with("[Transcription failed")
                }) {
                    if let Err(err) = crate::paste::copy_to_clipboard(&entry.text) {
                        log::warn!("Tray copy last transcript failed: {err}");
                    }
                }
            }
        }
        "quit" => {
            app.exit(0);
        }
        other if other.starts_with("model::") => {
            let model_id = other.trim_start_matches("model::").to_string();
            let settings_mgr = app.state::<Arc<SettingsManager>>();
            if let Ok((prev, next)) = settings_mgr.set_selected_model(model_id) {
                if prev.selected_model_id != next.selected_model_id {
                    let _ = SettingsChangedEvent(next).emit(app);
                    refresh_tray(app, None);
                }
            }
        }
        _ => {}
    }
}

pub fn setup_tray(app: &AppHandle, show_tray: bool) -> tauri::Result<()> {
    let snap = collect_tray_snapshot(app, Some(TrayVisualState::Idle));
    let menu = build_tray_menu(app, &snap)?;
    let icon = Image::new_owned(snap.rgba_icon.clone(), 32, 32);

    let mut tray_builder = TrayIconBuilder::with_id("voca-tray")
        .menu(&menu)
        .tooltip(&snap.status_text)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                set_macos_dock_visible(app, true);
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
        })
        .on_menu_event(|app, event| {
            handle_tray_menu_event(app, event.id.as_ref());
        });

    #[cfg(windows)]
    {
        tray_builder = tray_builder.show_menu_on_left_click(false);
    }

    #[cfg(target_os = "macos")]
    {
        tray_builder = if matches!(snap.visual, TrayVisualState::Idle) {
            tray_builder.icon_templated(icon)
        } else {
            tray_builder.icon(icon)
        };
    }

    #[cfg(not(target_os = "macos"))]
    {
        tray_builder = tray_builder.icon(icon);
    }

    let tray = tray_builder.build(app)?;
    let _ = tray.set_visible(show_tray);
    Ok(())
}

pub fn refresh_tray(app: &AppHandle, override_state: Option<TrayVisualState>) {
    let snap = collect_tray_snapshot(app, override_state);
    let app_main = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(tray) = app_main.tray_by_id("voca-tray") else {
            return;
        };
        if let Ok(menu) = build_tray_menu(&app_main, &snap) {
            let _ = tray.set_menu(Some(menu));
        }
        let _ = tray.set_tooltip(Some(&snap.status_text));
        let icon = Image::new_owned(snap.rgba_icon, 32, 32);
        #[cfg(target_os = "macos")]
        {
            if matches!(snap.visual, TrayVisualState::Idle) {
                let _ = tray.set_icon_templated(Some(icon));
            } else {
                let _ = tray.set_icon(Some(icon));
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = tray.set_icon(Some(icon));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_distinct_rgba_icons_for_all_states() {
        let idle_dark = render_tray_icon_rgba(TrayVisualState::Idle, false);
        let idle_light = render_tray_icon_rgba(TrayVisualState::Idle, true);
        let rec = render_tray_icon_rgba(TrayVisualState::Recording, false);
        let tr = render_tray_icon_rgba(TrayVisualState::Transcribing, false);
        let warn = render_tray_icon_rgba(TrayVisualState::Warning, false);

        assert_eq!(idle_dark.len(), 32 * 32 * 4);
        assert_eq!(idle_light.len(), 32 * 32 * 4);
        assert_eq!(rec.len(), 32 * 32 * 4);
        assert_eq!(tr.len(), 32 * 32 * 4);
        assert_eq!(warn.len(), 32 * 32 * 4);

        assert_ne!(idle_dark, idle_light);
        assert_ne!(idle_dark, rec);
        assert_ne!(idle_dark, tr);
        assert_ne!(idle_dark, warn);
        assert_ne!(rec, tr);
    }

    #[test]
    fn resolves_warning_over_idle_when_notice_active() {
        assert_eq!(
            resolve_state_from_notices(None, true),
            TrayVisualState::Warning
        );
        assert_eq!(
            resolve_state_from_notices(None, false),
            TrayVisualState::Idle
        );
        assert_eq!(
            resolve_state_from_notices(Some(TrayVisualState::Recording), true),
            TrayVisualState::Recording
        );
    }
}
