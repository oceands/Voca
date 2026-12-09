use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use enigo::{Enigo, Mouse, Settings};
use tauri::{AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, Size, WebviewWindow};

const IDLE_DOCK_W: f64 = 84.0;
const IDLE_DOCK_H: f64 = 26.0;

static OVERLAY_GEN: AtomicU64 = AtomicU64::new(0);
static LAST_CURSOR_ANCHOR: OnceLock<Mutex<Option<(i32, i32)>>> = OnceLock::new();

fn cursor_anchor_lock() -> &'static Mutex<Option<(i32, i32)>> {
    LAST_CURSOR_ANCHOR.get_or_init(|| Mutex::new(None))
}

fn current_cursor_pos() -> Option<(i32, i32)> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() {
                return Some((pt.x, pt.y));
            }
        }
    }
    if let Ok(enigo) = Enigo::new(&Settings::default()) {
        if let Ok(pos) = enigo.location() {
            return Some(pos);
        }
    }
    None
}

fn find_monitor_for_point(win: &WebviewWindow, pt: Option<(i32, i32)>) -> Option<Monitor> {
    if let (Some((cx, cy)), Ok(monitors)) = (pt, win.available_monitors()) {
        for m in monitors {
            let pos = m.position();
            let sz = m.size();
            let x0 = pos.x;
            let y0 = pos.y;
            let x1 = x0.saturating_add(sz.width as i32);
            let y1 = y0.saturating_add(sz.height as i32);
            if cx >= x0 && cx < x1 && cy >= y0 && cy < y1 {
                return Some(m);
            }
        }
    }
    win.primary_monitor().ok().flatten()
}

#[allow(clippy::too_many_arguments)]
pub fn compute_pill_origin(
    work_x: i32,
    work_y: i32,
    work_w: i32,
    work_h: i32,
    pw: i32,
    ph: i32,
    margin: i32,
    position: &str,
    cursor: Option<(i32, i32)>,
) -> (i32, i32) {
    let min_x = work_x + margin.min((work_w - pw).max(0) / 2);
    let max_x = (work_x + work_w - pw - margin).max(work_x);
    let min_y = work_y + margin.min((work_h - ph).max(0) / 2);
    let max_y = (work_y + work_h - ph - margin).max(work_y);

    match position {
        "top-center" => (
            (work_x + (work_w - pw) / 2).clamp(work_x, (work_x + work_w - pw).max(work_x)),
            min_y,
        ),
        "bottom-right" => (max_x, max_y),
        "bottom-left" => (min_x, max_y),
        "near-cursor" => {
            if let Some((cx, cy)) = cursor {
                let raw_x = cx - pw / 2;
                let above_y = cy - ph - 18;
                let below_y = cy + 24;
                let raw_y = if above_y >= min_y { above_y } else { below_y };
                let x = raw_x.clamp(min_x.min(max_x), max_x.max(min_x));
                let y = raw_y.clamp(min_y.min(max_y), max_y.max(min_y));
                (x, y)
            } else {
                (
                    (work_x + (work_w - pw) / 2).clamp(work_x, (work_x + work_w - pw).max(work_x)),
                    max_y,
                )
            }
        }
        _ => (
            (work_x + (work_w - pw) / 2).clamp(work_x, (work_x + work_w - pw).max(work_x)),
            max_y,
        ),
    }
}

#[cfg(target_os = "macos")]
mod macos_panel {
    use objc2_app_kit::NSWindowStyleMask;
    use tauri::{Manager, WebviewWindow};
    use tauri_nspanel::{
        tauri_panel, CollectionBehavior, ManagerExt as PanelManagerExt, PanelHandle, PanelLevel,
        WebviewWindowExt,
    };

    tauri_panel! {
        panel!(VocaPillPanel {
            config: {
                can_become_key_window: false,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })
    }

    pub fn ensure_panel(pill: &WebviewWindow) -> Option<PanelHandle<tauri::Wry>> {
        if let Ok(existing) = pill.app_handle().get_webview_panel(pill.label()) {
            return Some(existing);
        }
        let panel = pill.to_panel::<VocaPillPanel>().ok()?;
        panel.set_level(PanelLevel::Floating.value());
        panel.set_floating_panel(true);
        panel.set_hides_on_deactivate(false);
        panel.set_released_when_closed(false);
        panel.set_has_shadow(false);
        panel.set_opaque(false);
        let _ = panel.add_style_mask(NSWindowStyleMask::NonactivatingPanel);
        panel.set_collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .ignores_cycle()
                .value(),
        );
        Some(panel)
    }

    pub fn show_panel(pill: &WebviewWindow) {
        if let Some(panel) = ensure_panel(pill) {
            panel.order_front_regardless();
        } else {
            let _ = pill.show();
        }
    }

    pub fn hide_panel(pill: &WebviewWindow) {
        if let Ok(panel) = pill.app_handle().get_webview_panel(pill.label()) {
            panel.hide();
        } else {
            let _ = pill.hide();
        }
    }
}

fn idle_anchor_position(position: &str) -> &str {
    if position == "near-cursor" {
        "bottom-center"
    } else {
        position
    }
}

pub fn init_pill_window(pill: &WebviewWindow) {
    let _ = pill.set_shadow(false);
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW,
        };

        if let Ok(hwnd) = pill.hwnd() {
            let hwnd = HWND(hwnd.0);
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let desired = style | (WS_EX_NOACTIVATE.0 as isize) | (WS_EX_TOOLWINDOW.0 as isize);
                if desired != style {
                    let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = macos_panel::ensure_panel(pill);
    }
}

#[cfg(windows)]
fn apply_topmost_no_activate(pill: &WebviewWindow) {
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    };

    if let Ok(hwnd) = pill.hwnd() {
        unsafe {
            let _ = SetWindowPos(
                windows::Win32::Foundation::HWND(hwnd.0),
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn position_and_show_on_main(
    pill: &WebviewWindow,
    position: &str,
    pill_w: f64,
    pill_h: f64,
    cursor_anchor: Option<(i32, i32)>,
) {
    let w = pill_w.clamp(68.0, 620.0);
    let h = pill_h.clamp(24.0, 240.0);
    let _ = pill.set_size(Size::Logical(LogicalSize::new(w, h)));

    let effective_cursor = cursor_anchor.or_else(current_cursor_pos);
    if let Some(monitor) = find_monitor_for_point(pill, effective_cursor) {
        let wa = monitor.work_area();
        let scale = monitor.scale_factor();
        let pw = (w * scale) as i32;
        let ph = (h * scale) as i32;
        let margin = (20.0 * scale).round() as i32;

        let (x, y) = compute_pill_origin(
            wa.position.x,
            wa.position.y,
            wa.size.width as i32,
            wa.size.height as i32,
            pw,
            ph,
            margin,
            position,
            effective_cursor,
        );
        let _ = pill.set_position(PhysicalPosition::new(x, y));
    }

    #[cfg(target_os = "macos")]
    macos_panel::show_panel(pill);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pill.show();
    }
    #[cfg(windows)]
    apply_topmost_no_activate(pill);
}

pub fn current_gen() -> u64 {
    OVERLAY_GEN.load(Ordering::SeqCst)
}

pub fn show_pill(app: &AppHandle, position: &str, expanded: bool) {
    OVERLAY_GEN.fetch_add(1, Ordering::SeqCst);

    if position == "hidden" {
        hide_pill_now(app);
        return;
    }

    let (pill_w, pill_h) = if expanded {
        (548.0, 76.0)
    } else {
        (220.0, 64.0)
    };

    let app_main = app.clone();
    let position = position.to_string();
    let _ = app.run_on_main_thread(move || {
        let cursor = current_cursor_pos();
        {
            let mut guard = cursor_anchor_lock()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = cursor;
        }
        let Some(pill) = app_main.get_webview_window("pill") else {
            return;
        };
        position_and_show_on_main(&pill, &position, pill_w, pill_h, cursor);
    });
}

pub fn show_idle_dock(app: &AppHandle, position: &str) {
    OVERLAY_GEN.fetch_add(1, Ordering::SeqCst);

    if position == "hidden" {
        hide_pill_now(app);
        return;
    }

    let app_main = app.clone();
    let anchor = idle_anchor_position(position).to_string();
    let _ = app.run_on_main_thread(move || {
        {
            let mut guard = cursor_anchor_lock()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *guard = None;
        }
        let Some(pill) = app_main.get_webview_window("pill") else {
            return;
        };
        position_and_show_on_main(&pill, &anchor, IDLE_DOCK_W, IDLE_DOCK_H, None);
    });
}

pub fn hide_pill_now(app: &AppHandle) {
    OVERLAY_GEN.fetch_add(1, Ordering::SeqCst);
    let app_main = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(pill) = app_main.get_webview_window("pill") else {
            return;
        };
        let _ = pill.set_size(Size::Logical(LogicalSize::new(220.0, 64.0)));
        #[cfg(target_os = "macos")]
        macos_panel::hide_panel(&pill);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = pill.hide();
        }
    });
}

pub fn schedule_idle_dock(app: &AppHandle, delay_ms: u64, position: &str) {
    if position == "hidden" {
        schedule_hide_pill(app, delay_ms);
        return;
    }

    let expected_gen = OVERLAY_GEN.load(Ordering::SeqCst);
    let app_clone = app.clone();
    let anchor = idle_anchor_position(position).to_string();
    let _ = thread::Builder::new()
        .name("voca-pill-idle".to_string())
        .spawn(move || {
            thread::sleep(Duration::from_millis(delay_ms));
            if OVERLAY_GEN.load(Ordering::SeqCst) == expected_gen {
                let app_main = app_clone.clone();
                let _ = app_clone.run_on_main_thread(move || {
                    if OVERLAY_GEN.load(Ordering::SeqCst) != expected_gen {
                        return;
                    }
                    {
                        let mut guard = cursor_anchor_lock()
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner);
                        *guard = None;
                    }
                    if let Some(pill) = app_main.get_webview_window("pill") {
                        position_and_show_on_main(&pill, &anchor, IDLE_DOCK_W, IDLE_DOCK_H, None);
                    }
                });
            }
        });
}

pub fn schedule_hide_pill(app: &AppHandle, delay_ms: u64) {
    let expected_gen = OVERLAY_GEN.load(Ordering::SeqCst);
    let app_clone = app.clone();
    let _ = thread::Builder::new()
        .name("voca-pill-hide".to_string())
        .spawn(move || {
            thread::sleep(Duration::from_millis(delay_ms));
            if OVERLAY_GEN.load(Ordering::SeqCst) == expected_gen {
                let app_main = app_clone.clone();
                let _ = app_clone.run_on_main_thread(move || {
                    if OVERLAY_GEN.load(Ordering::SeqCst) != expected_gen {
                        return;
                    }
                    if let Some(pill) = app_main.get_webview_window("pill") {
                        let _ = pill.set_size(Size::Logical(LogicalSize::new(220.0, 64.0)));
                        #[cfg(target_os = "macos")]
                        macos_panel::hide_panel(&pill);
                        #[cfg(not(target_os = "macos"))]
                        {
                            let _ = pill.hide();
                        }
                    }
                });
            }
        });
}

pub fn resize_pill_dims(
    app: &AppHandle,
    visible: bool,
    position: &str,
    pill_w: f64,
    pill_h: f64,
    only_if_visible: bool,
) {
    if !visible || position == "hidden" {
        hide_pill_now(app);
        return;
    }

    let cached_cursor = *cursor_anchor_lock()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let effective_pos = if position == "near-cursor" && cached_cursor.is_none() {
        "bottom-center"
    } else {
        position
    };
    let app_main = app.clone();
    let effective_pos = effective_pos.to_string();
    let _ = app.run_on_main_thread(move || {
        let Some(pill) = app_main.get_webview_window("pill") else {
            return;
        };

        if only_if_visible && !pill.is_visible().unwrap_or(false) {
            return;
        }

        position_and_show_on_main(&pill, &effective_pos, pill_w, pill_h, cached_cursor);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_pill_origin_supports_secondary_monitors_and_clamps_near_cursor() {
        let (bx, by) =
            compute_pill_origin(-1920, 0, 1920, 1040, 220, 64, 20, "bottom-center", None);
        assert_eq!(bx, -1920 + (1920 - 220) / 2);
        assert_eq!(by, 1040 - 64 - 20);

        let (nx, ny) = compute_pill_origin(
            1920,
            0,
            2560,
            1400,
            220,
            64,
            20,
            "near-cursor",
            Some((1925, 10)),
        );
        assert_eq!(nx, 1940);
        assert!(ny >= 20 && ny <= 1400 - 64 - 20);
    }

    #[test]
    fn generation_bump_invalidates_stale_hide_token() {
        let g1 = OVERLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let g2 = OVERLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        assert_ne!(g1, g2);
        assert_eq!(OVERLAY_GEN.load(Ordering::SeqCst), g2);
    }
}
