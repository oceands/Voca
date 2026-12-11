pub mod input;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod tx;
#[cfg(windows)]
pub mod windows;

use arboard::Clipboard;
use std::time::Duration;
use tauri::AppHandle;

pub use tx::PasteError;

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn normalize_app_name(raw_name: &str) -> String {
    let tail = raw_name
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(raw_name)
        .trim();
    let stem = if tail.len() >= 4 && tail[tail.len() - 4..].eq_ignore_ascii_case(".exe") {
        &tail[..tail.len() - 4]
    } else {
        tail
    };
    let lower = stem.to_ascii_lowercase();
    match lower.as_str() {
        "code" => "VS Code".to_string(),
        "chrome" => "Chrome".to_string(),
        "msedge" => "Edge".to_string(),
        "firefox" => "Firefox".to_string(),
        "notepad" => "Notepad".to_string(),
        "slack" => "Slack".to_string(),
        "discord" => "Discord".to_string(),
        "notion" => "Notion".to_string(),
        "obsidian" => "Obsidian".to_string(),
        "windowsterminal" => "Terminal".to_string(),
        "cursor" => "Cursor".to_string(),
        "winword" => "Word".to_string(),
        "excel" => "Excel".to_string(),
        "olk" | "outlook" => "Outlook".to_string(),
        "ms-teams" | "teams" => "Teams".to_string(),
        "voca" => "Voca".to_string(),
        "" => "Desktop".to_string(),
        _ => stem
            .split(|c: char| c == '-' || c == '_' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        let first_up: String = first.to_uppercase().collect();
                        let rest: String = chars.as_str().to_lowercase();
                        format!("{first_up}{rest}")
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub fn detect_foreground_app(app: &AppHandle) -> String {
    #[cfg(windows)]
    {
        let _ = app;
        windows::detect_foreground_app().unwrap_or_else(|| "Desktop".to_string())
    }
    #[cfg(target_os = "macos")]
    {
        macos::detect_foreground_app(app).unwrap_or_else(|| "Desktop".to_string())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = app;
        "Desktop".to_string()
    }
}

pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    tx::serialize_paste(|| {
        let mut clipboard = Clipboard::new().map_err(|e| e.to_string())?;
        clipboard
            .set_text(text.to_string())
            .map_err(|e| e.to_string())
    })
}

fn legacy_clipboard_restore(app: &AppHandle, text: &str) -> Result<(), PasteError> {
    let mut clipboard = Clipboard::new().map_err(|e| PasteError::Failed(e.to_string()))?;
    let previous = clipboard.get_text().ok();
    clipboard
        .set_text(text.to_string())
        .map_err(|e| PasteError::Failed(e.to_string()))?;

    std::thread::sleep(Duration::from_millis(45));
    input::send_paste_chord(app).map_err(PasteError::Failed)?;
    std::thread::sleep(Duration::from_millis(220));

    if let Some(prev_text) = previous {
        let _ = clipboard.set_text(prev_text);
    }
    Ok(())
}

pub fn inject_text(app: &AppHandle, text: &str, method: &str) -> Result<(), PasteError> {
    let clean = text.trim();
    if clean.is_empty() {
        return Ok(());
    }

    tx::serialize_paste(|| match method {
        "clipboard-only" => {
            let mut clipboard = Clipboard::new().map_err(|e| PasteError::Failed(e.to_string()))?;
            clipboard
                .set_text(clean.to_string())
                .map_err(|e| PasteError::Failed(e.to_string()))?;
            Ok(())
        }
        "direct-keys" => input::type_text_direct(app, clean).map_err(PasteError::Failed),
        _ => {
            #[cfg(windows)]
            {
                match windows::paste_with_restore(clean) {
                    Ok(()) => Ok(()),
                    Err(e @ PasteError::BlockedByAdmin(_)) => Err(e),
                    Err(err) => {
                        log::warn!("Windows delayed clipboard restore failed ({err}); falling back to legacy restore");
                        legacy_clipboard_restore(app, clean)
                    }
                }
            }
            #[cfg(target_os = "macos")]
            {
                match macos::paste_with_restore(app, clean) {
                    Ok(()) => Ok(()),
                    Err(err) => {
                        log::warn!("macOS lazy NSPasteboard restore failed ({err}); falling back to legacy restore");
                        legacy_clipboard_restore(app, clean)
                    }
                }
            }
            #[cfg(not(any(windows, target_os = "macos")))]
            {
                legacy_clipboard_restore(app, clean)
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn paste_error_distinguishes_uipi_admin_block() {
        let err = PasteError::BlockedByAdmin("Elevated window".to_string());
        assert_eq!(err.to_string(), "Elevated window");
        assert!(matches!(err, PasteError::BlockedByAdmin(_)));
        assert!(tx::MAX_SNAPSHOT_BYTES == 64 * 1024 * 1024);
    }

    #[test]
    fn serialize_paste_runs_exclusively() {
        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..4 {
            let inf = Arc::clone(&in_flight);
            let mx = Arc::clone(&max_seen);
            handles.push(std::thread::spawn(move || {
                tx::serialize_paste(|| {
                    let curr = inf.fetch_add(1, Ordering::SeqCst) + 1;
                    mx.fetch_max(curr, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(15));
                    inf.fetch_sub(1, Ordering::SeqCst);
                });
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        assert_eq!(max_seen.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn normalizes_executable_stems_to_display_names() {
        assert_eq!(normalize_app_name("Code.exe"), "VS Code");
        assert_eq!(
            normalize_app_name("C:\\Windows\\System32\\Notepad.exe"),
            "Notepad"
        );
        assert_eq!(normalize_app_name("chrome.exe"), "Chrome");
        assert_eq!(normalize_app_name("msedge.exe"), "Edge");
        assert_eq!(normalize_app_name("WindowsTerminal.exe"), "Terminal");
        assert_eq!(normalize_app_name("WINWORD.EXE"), "Word");
        assert_eq!(normalize_app_name("olk.exe"), "Outlook");
        assert_eq!(normalize_app_name("ms-teams.exe"), "Teams");
        assert_eq!(normalize_app_name("voca.exe"), "Voca");
        assert_eq!(normalize_app_name("my-custom_app.exe"), "My Custom App");
    }
}
