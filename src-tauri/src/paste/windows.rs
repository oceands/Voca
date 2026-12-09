use std::ffi::c_void;
use std::path::Path;
use std::ptr;
use std::sync::{Arc, Mutex, Once};
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GlobalFree, SetLastError, ERROR_ACCESS_DENIED, HANDLE, HGLOBAL, HINSTANCE, HWND,
    LPARAM, LRESULT, NO_ERROR, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, EnumChildWindows,
    GetForegroundWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
    MsgWaitForMultipleObjects, PeekMessageW, RegisterClassW, SetWindowLongPtrW, TranslateMessage,
    HWND_MESSAGE, MSG, PM_REMOVE, QS_ALLINPUT, WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD,
    WM_RENDERALLFORMATS, WM_RENDERFORMAT, WNDCLASSW,
};

use super::input::send_paste_chord_windows;
use super::tx::{
    PasteError, FIRST_RENDER_TIMEOUT_MS, MAX_SNAPSHOT_BYTES, MAX_WAIT_MS, QUIET_PERIOD_MS,
};

const CF_BITMAP: u32 = 2;
const CF_METAFILEPICT: u32 = 3;
const CF_DIB: u32 = 8;
const CF_PALETTE: u32 = 9;
const CF_UNICODETEXT: u32 = 13;
const CF_ENHMETAFILE: u32 = 14;
const CF_DIBV5: u32 = 17;
const CF_OWNERDISPLAY: u32 = 0x0080;
const CF_DSPTEXT: u32 = 0x0081;
const CF_DSPBITMAP: u32 = 0x0082;
const CF_DSPMETAFILEPICT: u32 = 0x0083;
const CF_DSPENHMETAFILE: u32 = 0x008E;

struct OwnedHandle(HANDLE);
impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

enum TokenIntegrity {
    Rid(u32),
    AccessDenied,
    Unknown,
}

unsafe fn query_process_integrity(proc_handle: HANDLE) -> TokenIntegrity {
    let mut tok = HANDLE::default();
    if let Err(err) = OpenProcessToken(proc_handle, TOKEN_QUERY, &mut tok) {
        if err.code() == ERROR_ACCESS_DENIED.to_hresult() {
            return TokenIntegrity::AccessDenied;
        }
        return TokenIntegrity::Unknown;
    }
    let _tok_guard = OwnedHandle(tok);

    let mut needed = 0u32;
    let _ = GetTokenInformation(tok, TokenIntegrityLevel, None, 0, &mut needed);
    if needed == 0 {
        return TokenIntegrity::Unknown;
    }

    // 8-byte aligned stack buffer avoids misaligned TOKEN_MANDATORY_LABEL casts.
    let mut stack_buf = [0u64; 16];
    let mut heap_buf: Vec<u64> = Vec::new();
    let buf_slice: &mut [u64] = if (needed as usize) <= std::mem::size_of_val(&stack_buf) {
        &mut stack_buf
    } else {
        let words = (needed as usize).div_ceil(std::mem::size_of::<u64>());
        heap_buf.resize(words, 0);
        &mut heap_buf
    };

    if GetTokenInformation(
        tok,
        TokenIntegrityLevel,
        Some(buf_slice.as_mut_ptr().cast::<c_void>()),
        std::mem::size_of_val(buf_slice) as u32,
        &mut needed,
    )
    .is_err()
    {
        return TokenIntegrity::Unknown;
    }

    let label = &*(buf_slice.as_ptr() as *const TOKEN_MANDATORY_LABEL);
    let sid = label.Label.Sid;
    if sid.0.is_null() {
        return TokenIntegrity::Unknown;
    }
    let count_ptr = GetSidSubAuthorityCount(sid);
    if count_ptr.is_null() || *count_ptr == 0 {
        return TokenIntegrity::Unknown;
    }
    let last_idx = (*count_ptr - 1) as u32;
    let rid_ptr = GetSidSubAuthority(sid, last_idx);
    if rid_ptr.is_null() {
        return TokenIntegrity::Unknown;
    }
    TokenIntegrity::Rid(*rid_ptr)
}

pub fn check_foreground_uipi() -> Result<(), PasteError> {
    unsafe {
        let fg_hwnd = GetForegroundWindow();
        if fg_hwnd.0.is_null() {
            return Ok(());
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg_hwnd, Some(&mut fg_pid));
        if fg_pid == 0 || fg_pid == std::process::id() {
            return Ok(());
        }

        let TokenIntegrity::Rid(self_rid) = query_process_integrity(GetCurrentProcess()) else {
            return Ok(());
        };

        match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, fg_pid) {
            Ok(fg_proc) => {
                let _proc_guard = OwnedHandle(fg_proc);
                match query_process_integrity(fg_proc) {
                    TokenIntegrity::Rid(fg_rid) if fg_rid > self_rid => {
                        log::warn!(
                            "UIPI blocked paste: foreground pid={fg_pid}, fg_rid=0x{fg_rid:X}, self_rid=0x{self_rid:X}"
                        );
                        Err(PasteError::BlockedByAdmin(
                            "Active window is running as Administrator — Windows blocked automatic paste. Your transcript is saved in History."
                                .to_string(),
                        ))
                    }
                    TokenIntegrity::AccessDenied if self_rid < 0x3000 => {
                        log::warn!(
                            "UIPI blocked paste (token access denied): foreground pid={fg_pid}, self_rid=0x{self_rid:X}"
                        );
                        Err(PasteError::BlockedByAdmin(
                            "Active window is elevated — Windows UIPI blocked automatic paste. Your transcript is saved in History."
                                .to_string(),
                        ))
                    }
                    _ => Ok(()),
                }
            }
            Err(err) if err.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                log::warn!(
                    "UIPI blocked paste (process access denied): foreground pid={fg_pid}, self_rid=0x{self_rid:X}"
                );
                Err(PasteError::BlockedByAdmin(
                    "Active window is running as Administrator — Windows blocked automatic paste. Your transcript is saved in History."
                        .to_string(),
                ))
            }
            Err(_) => Ok(()),
        }
    }
}

unsafe fn query_process_exe_stem(pid: u32) -> Option<String> {
    let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let _guard = OwnedHandle(proc_handle);
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    QueryFullProcessImageNameW(
        proc_handle,
        PROCESS_NAME_WIN32,
        PWSTR(buf.as_mut_ptr()),
        &mut len,
    )
    .ok()?;
    let full = String::from_utf16_lossy(&buf[..len as usize]);
    Path::new(&full)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
}

struct UwpChildSearch {
    host_pid: u32,
    child_pid: Option<u32>,
}

unsafe extern "system" fn find_uwp_child_proc(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    let state = &mut *(lparam.0 as *mut UwpChildSearch);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != 0 && pid != state.host_pid {
        state.child_pid = Some(pid);
        return false.into();
    }
    true.into()
}

pub fn detect_foreground_app() -> Option<String> {
    unsafe {
        let fg_hwnd = GetForegroundWindow();
        if fg_hwnd.0.is_null() {
            return None;
        }
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg_hwnd, Some(&mut fg_pid));
        if fg_pid == 0 {
            return None;
        }

        let stem = query_process_exe_stem(fg_pid)?;
        if stem.eq_ignore_ascii_case("ApplicationFrameHost") {
            let mut search = UwpChildSearch {
                host_pid: fg_pid,
                child_pid: None,
            };
            let _ = EnumChildWindows(
                Some(fg_hwnd),
                Some(find_uwp_child_proc),
                LPARAM(&mut search as *mut UwpChildSearch as isize),
            );
            if let Some(child_pid) = search.child_pid {
                if let Some(child_stem) = query_process_exe_stem(child_pid) {
                    if !child_stem.eq_ignore_ascii_case("ApplicationFrameHost") {
                        return Some(super::normalize_app_name(&child_stem));
                    }
                }
            }

            let mut title_buf = [0u16; 256];
            let title_len = GetWindowTextW(fg_hwnd, &mut title_buf);
            if title_len > 0 {
                let title = String::from_utf16_lossy(&title_buf[..title_len as usize]);
                let candidate = title.rsplit(" - ").next().unwrap_or(&title).trim();
                if !candidate.is_empty() {
                    return Some(candidate.to_string());
                }
            }
        }

        Some(super::normalize_app_name(&stem))
    }
}

struct FormatEntry {
    format: u32,
    data: Vec<u8>,
}

struct ClipboardSnapshot {
    entries: Vec<FormatEntry>,
}

fn is_non_hglobal_gdi_format(fmt: u32) -> bool {
    matches!(
        fmt,
        CF_BITMAP
            | CF_METAFILEPICT
            | CF_PALETTE
            | CF_ENHMETAFILE
            | CF_OWNERDISPLAY
            | CF_DSPTEXT
            | CF_DSPBITMAP
            | CF_DSPMETAFILEPICT
            | CF_DSPENHMETAFILE
    )
}

unsafe fn opt_out_formats() -> [u32; 3] {
    [
        RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")),
        RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")),
        RegisterClipboardFormatW(w!("CanUploadToCloudClipboard")),
    ]
}

unsafe fn copy_hbitmap_as_dib(handle: HANDLE, remaining_budget: usize) -> Option<Vec<u8>> {
    let hbm = HBITMAP(handle.0);
    let mut bmp = BITMAP::default();
    if GetObjectW(
        hbm.into(),
        std::mem::size_of::<BITMAP>() as i32,
        Some((&mut bmp as *mut BITMAP).cast()),
    ) == 0
    {
        return None;
    }
    if bmp.bmWidth <= 0 || bmp.bmHeight == 0 {
        return None;
    }

    let width = bmp.bmWidth;
    let height = bmp.bmHeight.abs();
    let stride = (width as usize).checked_mul(4)?;
    let pixel_bytes_len = stride.checked_mul(height as usize)?;
    let header_len = std::mem::size_of::<BITMAPINFOHEADER>();
    let total_len = header_len.checked_add(pixel_bytes_len)?;
    if total_len > remaining_budget {
        return None;
    }

    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: header_len as u32,
            biWidth: width,
            biHeight: height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: pixel_bytes_len as u32,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut out = vec![0u8; total_len];
    let hdc: HDC = GetDC(None);
    let copied = GetDIBits(
        hdc,
        hbm,
        0,
        height as u32,
        Some(out[header_len..].as_mut_ptr().cast()),
        &mut bmi,
        DIB_RGB_COLORS,
    );
    let _ = ReleaseDC(None, hdc);
    if copied == 0 {
        return None;
    }

    let header_slice = std::slice::from_raw_parts(
        (&bmi.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),
        header_len,
    );
    out[..header_len].copy_from_slice(header_slice);
    Some(out)
}

impl ClipboardSnapshot {
    unsafe fn capture(excluded: &[u32; 3]) -> Self {
        let mut entries = Vec::new();
        let mut total_bytes = 0usize;
        let mut has_dib = false;
        let mut saw_bitmap = false;

        let mut fmt = EnumClipboardFormats(0);
        while fmt != 0 {
            if excluded.contains(&fmt) {
                fmt = EnumClipboardFormats(fmt);
                continue;
            }
            if fmt == CF_BITMAP {
                saw_bitmap = true;
                fmt = EnumClipboardFormats(fmt);
                continue;
            }
            if is_non_hglobal_gdi_format(fmt) {
                fmt = EnumClipboardFormats(fmt);
                continue;
            }
            if fmt == CF_DIB || fmt == CF_DIBV5 {
                has_dib = true;
            }

            if let Ok(handle) = GetClipboardData(fmt) {
                let hglobal = HGLOBAL(handle.0);
                let size = GlobalSize(hglobal);
                if size > 0 && total_bytes + size <= MAX_SNAPSHOT_BYTES {
                    let locked = GlobalLock(hglobal);
                    if !locked.is_null() {
                        let slice = std::slice::from_raw_parts(locked.cast::<u8>(), size);
                        entries.push(FormatEntry {
                            format: fmt,
                            data: slice.to_vec(),
                        });
                        total_bytes += size;
                        let _ = GlobalUnlock(hglobal);
                    }
                }
            }

            fmt = EnumClipboardFormats(fmt);
        }

        if saw_bitmap && !has_dib && total_bytes < MAX_SNAPSHOT_BYTES {
            if let Ok(handle) = GetClipboardData(CF_BITMAP) {
                if let Some(dib_bytes) =
                    copy_hbitmap_as_dib(handle, MAX_SNAPSHOT_BYTES - total_bytes)
                {
                    entries.push(FormatEntry {
                        format: CF_DIB,
                        data: dib_bytes,
                    });
                }
            }
        }

        Self { entries }
    }

    unsafe fn restore(&self) -> Result<(), String> {
        EmptyClipboard().map_err(|e| format!("EmptyClipboard restore failed: {e}"))?;
        for entry in &self.entries {
            if let Ok(hmem) = alloc_hglobal(&entry.data) {
                if SetClipboardData(entry.format, Some(HANDLE(hmem.0))).is_err() {
                    let _ = GlobalFree(Some(hmem));
                }
            }
        }
        Ok(())
    }
}

unsafe fn alloc_hglobal(bytes: &[u8]) -> Result<HGLOBAL, String> {
    let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))
        .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
    let locked = GlobalLock(hmem);
    if locked.is_null() {
        let _ = GlobalFree(Some(hmem));
        return Err("GlobalLock returned null".to_string());
    }
    if !bytes.is_empty() {
        ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast::<u8>(), bytes.len());
    }
    let _ = GlobalUnlock(hmem);
    Ok(hmem)
}

unsafe fn open_clipboard_with_retry(hwnd: HWND) -> Result<(), String> {
    for _ in 0..10 {
        if OpenClipboard(Some(hwnd)).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(15));
    }
    Err("Timed out opening Windows clipboard".to_string())
}

unsafe fn publish_opt_out_markers(excluded: &[u32; 3]) {
    // [0] ExcludeClipboardContentFromMonitorProcessing = 1 (DWORD)
    // [1] CanIncludeInClipboardHistory = 0 (DWORD)
    // [2] CanUploadToCloudClipboard = 0 (DWORD)
    let values = [1u32.to_le_bytes(), 0u32.to_le_bytes(), 0u32.to_le_bytes()];
    for (&fmt, val_bytes) in excluded.iter().zip(values.iter()) {
        if fmt != 0 {
            if let Ok(hmem) = alloc_hglobal(val_bytes) {
                if SetClipboardData(fmt, Some(HANDLE(hmem.0))).is_err() {
                    let _ = GlobalFree(Some(hmem));
                }
            }
        }
    }
}

struct RenderState {
    utf16_bytes: Vec<u8>,
    injected_at: Arc<Mutex<Option<Instant>>>,
    rendered: bool,
    last_render_at: Option<Instant>,
    ownership_lost: bool,
    restoring: bool,
    expected_seq: u32,
}

unsafe extern "system" fn clipboard_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA)
        as *mut RenderState;
    if !ptr.is_null() {
        let state = &mut *ptr;
        match msg {
            WM_RENDERFORMAT => {
                if wparam.0 as u32 == CF_UNICODETEXT {
                    if let Ok(hmem) = alloc_hglobal(&state.utf16_bytes) {
                        if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                            let _ = GlobalFree(Some(hmem));
                        } else {
                            state.expected_seq = GetClipboardSequenceNumber();
                            let inj = state.injected_at.lock().ok().and_then(|g| *g);
                            if let Some(t_inj) = inj {
                                state.rendered = true;
                                state.last_render_at = Some(Instant::now());
                                log::info!(
                                    "Windows paste read receipt after {}ms",
                                    t_inj.elapsed().as_millis()
                                );
                            } else {
                                log::info!(
                                    "Windows clipboard pre-injection watcher read served (ignored for restore timer)"
                                );
                            }
                        }
                    }
                }
                return LRESULT(0);
            }
            WM_RENDERALLFORMATS => {
                if !state.ownership_lost && open_clipboard_with_retry(hwnd).is_ok() {
                    if let Ok(hmem) = alloc_hglobal(&state.utf16_bytes) {
                        if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                            let _ = GlobalFree(Some(hmem));
                        }
                    }
                    let _ = CloseClipboard();
                }
                return LRESULT(0);
            }
            WM_DESTROYCLIPBOARD => {
                if !state.restoring {
                    state.ownership_lost = true;
                    log::warn!(
                        "Windows clipboard ownership lost before restore (WM_DESTROYCLIPBOARD)"
                    );
                }
                return LRESULT(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

static CLASS_INIT: Once = Once::new();
const CLASS_NAME: PCWSTR = w!("VocaClipboardProxy");

unsafe fn module_hinstance() -> HINSTANCE {
    GetModuleHandleW(PCWSTR::null())
        .map(|m| HINSTANCE(m.0))
        .unwrap_or_default()
}

unsafe fn create_proxy_window() -> Result<HWND, String> {
    let hinst = module_hinstance();
    CLASS_INIT.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(clipboard_wndproc),
            hInstance: hinst,
            lpszClassName: CLASS_NAME,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
    });

    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        CLASS_NAME,
        w!("VocaClipboardProxy"),
        WINDOW_STYLE::default(),
        0,
        0,
        0,
        0,
        Some(HWND_MESSAGE),
        None,
        Some(hinst),
        None,
    )
    .map_err(|e| format!("Failed to create clipboard proxy window: {e}"))
}

pub fn paste_with_restore(text: &str) -> Result<(), PasteError> {
    check_foreground_uipi()?;

    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    let mut utf16_bytes = Vec::with_capacity(utf16.len() * 2);
    for unit in utf16 {
        utf16_bytes.extend_from_slice(&unit.to_le_bytes());
    }

    unsafe {
        let hwnd = create_proxy_window().map_err(PasteError::Failed)?;
        struct WindowGuard(HWND);
        impl Drop for WindowGuard {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        let _hwnd_guard = WindowGuard(hwnd);

        let injected_at: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
        let mut render_state = RenderState {
            utf16_bytes,
            injected_at: Arc::clone(&injected_at),
            rendered: false,
            last_render_at: None,
            ownership_lost: false,
            restoring: false,
            expected_seq: 0,
        };
        struct UserDataGuard(HWND);
        impl Drop for UserDataGuard {
            fn drop(&mut self) {
                unsafe {
                    SetWindowLongPtrW(
                        self.0,
                        windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        0,
                    );
                }
            }
        }
        SetWindowLongPtrW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            (&mut render_state as *mut RenderState) as isize,
        );
        let _userdata_guard = UserDataGuard(hwnd);

        let opt_outs = opt_out_formats();
        open_clipboard_with_retry(hwnd).map_err(PasteError::Failed)?;
        let snapshot = ClipboardSnapshot::capture(&opt_outs);

        if let Err(e) = EmptyClipboard() {
            let _ = CloseClipboard();
            return Err(PasteError::Failed(format!("EmptyClipboard failed: {e}")));
        }

        publish_opt_out_markers(&opt_outs);

        SetLastError(NO_ERROR);
        if let Err(err) = SetClipboardData(CF_UNICODETEXT, None) {
            if err.code().0 != 0 {
                let _ = snapshot.restore();
                let _ = CloseClipboard();
                return Err(PasteError::Failed(format!(
                    "SetClipboardData delayed render failed: {err}"
                )));
            }
        }

        render_state.expected_seq = GetClipboardSequenceNumber();
        let _ = CloseClipboard();
        log::info!(
            "Windows delayed clipboard published (snapshot_formats={}, seq={})",
            snapshot.entries.len(),
            render_state.expected_seq
        );

        let injected_for_thread = Arc::clone(&injected_at);
        let key_thread = thread::Builder::new()
            .name("voca-paste-keys".to_string())
            .spawn(move || {
                thread::sleep(Duration::from_millis(25));
                if let Ok(mut guard) = injected_for_thread.lock() {
                    *guard = Some(Instant::now());
                }
                send_paste_chord_windows()
            })
            .map_err(|e| PasteError::Failed(format!("Failed to spawn paste key thread: {e}")))?;

        let started_at = Instant::now();
        loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            if render_state.ownership_lost {
                break;
            }
            if let Some(rendered_at) = render_state.last_render_at {
                if rendered_at.elapsed() >= Duration::from_millis(QUIET_PERIOD_MS) {
                    break;
                }
            } else if started_at.elapsed() >= Duration::from_millis(FIRST_RENDER_TIMEOUT_MS) {
                log::warn!(
                    "Windows paste timed out waiting for target app read after {}ms",
                    FIRST_RENDER_TIMEOUT_MS
                );
                break;
            }
            if started_at.elapsed() >= Duration::from_millis(MAX_WAIT_MS) {
                log::warn!("Windows paste hit max wait cap ({}ms)", MAX_WAIT_MS);
                break;
            }

            let _ = MsgWaitForMultipleObjects(None, false, 20, QS_ALLINPUT);
        }

        let key_res = key_thread
            .join()
            .map_err(|_| PasteError::Failed("Paste key thread panicked".to_string()))?;

        if !render_state.ownership_lost
            && GetClipboardSequenceNumber() == render_state.expected_seq
            && open_clipboard_with_retry(hwnd).is_ok()
        {
            render_state.restoring = true;
            if let Err(err) = snapshot.restore() {
                log::warn!("Windows clipboard restore error: {err}");
            } else {
                log::info!(
                    "Windows clipboard restored ({} formats)",
                    snapshot.entries.len()
                );
            }
            let _ = CloseClipboard();
        }

        key_res.map_err(PasteError::Failed)?;
        Ok(())
    }
}
