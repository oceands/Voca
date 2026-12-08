use std::thread;
use std::time::Duration;

use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard, Settings,
};
use tauri::AppHandle;

const KEY_CHORD_PRE_CLICK_HOLD_MS: u64 = 25;
const KEY_CHORD_POST_CLICK_HOLD_MS: u64 = 100;

#[cfg(target_os = "macos")]
mod macos_layout {
    use std::ffi::c_void;

    type CFDataRef = *const c_void;
    type TISInputSourceRef = *const c_void;

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> TISInputSourceRef;
        fn TISGetInputSourceProperty(
            input_source: TISInputSourceRef,
            property_key: *const c_void,
        ) -> *const c_void;
        fn UCKeyTranslate(
            key_layout_ptr: *const u8,
            virtual_key_code: u16,
            key_action: u16,
            modifier_key_state: u32,
            keyboard_type: u32,
            key_translate_options: u32,
            dead_key_state: *mut u32,
            max_string_length: usize,
            actual_string_length: *mut usize,
            unicode_string: *mut u16,
        ) -> i32;
        fn LMGetKbdType() -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFDataGetBytePtr(the_data: CFDataRef) -> *const u8;
    }

    const KVK_ANSI_V: u16 = 9;
    const KUC_KEY_ACTION_DISPLAY: u16 = 3;
    const KUC_KEY_TRANSLATE_NO_DEAD_KEYS_MASK: u32 = 1;

    pub fn keycode_for_v() -> u16 {
        unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return KVK_ANSI_V;
            }
            let data_ref = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            if data_ref.is_null() {
                CFRelease(source);
                return KVK_ANSI_V;
            }
            let layout_ptr = CFDataGetBytePtr(data_ref);
            if layout_ptr.is_null() {
                CFRelease(source);
                return KVK_ANSI_V;
            }

            let kbd_type = LMGetKbdType() as u32;
            let mut found = None;
            for keycode in 0..128u16 {
                let mut dead_key_state = 0u32;
                let mut actual_len = 0usize;
                let mut chars = [0u16; 4];
                let status = UCKeyTranslate(
                    layout_ptr,
                    keycode,
                    KUC_KEY_ACTION_DISPLAY,
                    0,
                    kbd_type,
                    KUC_KEY_TRANSLATE_NO_DEAD_KEYS_MASK,
                    &mut dead_key_state,
                    chars.len(),
                    &mut actual_len,
                    chars.as_mut_ptr(),
                );
                if status == 0
                    && actual_len == 1
                    && (chars[0] == b'v' as u16 || chars[0] == b'V' as u16)
                {
                    found = Some(keycode);
                    break;
                }
            }
            CFRelease(source);
            found.unwrap_or(KVK_ANSI_V)
        }
    }
}

#[cfg(target_os = "macos")]
fn run_on_main_sync<F, T>(app: &AppHandle, f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(f());
    })
    .map_err(|e| format!("Failed to dispatch input onto macOS main thread: {e}"))?;
    rx.recv()
        .map_err(|_| "macOS main-thread input channel closed".to_string())?
}

#[cfg(windows)]
pub fn send_paste_chord_windows() -> Result<(), String> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
    // Release left/right Shift and Alt/AltGr cleanly if still held from a shortcut.
    let _ = enigo.key(Key::LShift, Release);
    let _ = enigo.key(Key::RShift, Release);
    let _ = enigo.key(Key::Shift, Release);
    let _ = enigo.key(Key::Other(0xA4), Release); // VK_LMENU
    let _ = enigo.key(Key::Other(0xA5), Release); // VK_RMENU
    let _ = enigo.key(Key::Alt, Release);

    enigo
        .key(Key::Control, Press)
        .map_err(|e| format!("Failed to press Ctrl for paste: {e}"))?;
    thread::sleep(Duration::from_millis(KEY_CHORD_PRE_CLICK_HOLD_MS));
    enigo
        .key(Key::Other(0x56), Click)
        .map_err(|e| format!("Failed to send V key for paste: {e}"))?;
    thread::sleep(Duration::from_millis(KEY_CHORD_POST_CLICK_HOLD_MS));
    enigo
        .key(Key::Control, Release)
        .map_err(|e| format!("Failed to release Ctrl after paste: {e}"))?;
    Ok(())
}

pub fn send_paste_chord(app: &AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = app;
        send_paste_chord_windows()
    }
    #[cfg(target_os = "macos")]
    {
        run_on_main_sync(app, || {
            let keycode = macos_layout::keycode_for_v();
            let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
            enigo
                .key(Key::Meta, Press)
                .map_err(|e| format!("Failed to press Cmd for paste: {e}"))?;
            thread::sleep(Duration::from_millis(KEY_CHORD_PRE_CLICK_HOLD_MS));
            enigo
                .key(Key::Other(keycode as u32), Click)
                .map_err(|e| format!("Failed to send V key for paste: {e}"))?;
            thread::sleep(Duration::from_millis(KEY_CHORD_POST_CLICK_HOLD_MS));
            enigo
                .key(Key::Meta, Release)
                .map_err(|e| format!("Failed to release Cmd after paste: {e}"))?;
            Ok(())
        })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = app;
        let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
        enigo
            .key(Key::Control, Press)
            .map_err(|e| format!("Failed to press Ctrl for paste: {e}"))?;
        thread::sleep(Duration::from_millis(KEY_CHORD_PRE_CLICK_HOLD_MS));
        enigo
            .key(Key::Unicode('v'), Click)
            .map_err(|e| format!("Failed to send V key for paste: {e}"))?;
        thread::sleep(Duration::from_millis(KEY_CHORD_POST_CLICK_HOLD_MS));
        enigo
            .key(Key::Control, Release)
            .map_err(|e| format!("Failed to release Ctrl after paste: {e}"))?;
        Ok(())
    }
}

pub fn type_text_direct(app: &AppHandle, text: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let owned = text.to_string();
        run_on_main_sync(app, move || {
            let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
            enigo.text(&owned).map_err(|e| e.to_string())
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        let mut enigo = Enigo::new(&Settings::default()).map_err(|e| e.to_string())?;
        enigo.text(text).map_err(|e| e.to_string())
    }
}
