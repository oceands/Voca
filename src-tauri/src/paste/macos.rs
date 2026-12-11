use std::cell::RefCell;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardItem, NSPasteboardTypeOwner, NSPasteboardTypeString,
    NSPasteboardWriting, NSWorkspace,
};
use objc2_foundation::{NSArray, NSData, NSObject, NSObjectProtocol, NSString};
use tauri::AppHandle;

use super::input::send_paste_chord;
use super::tx::{
    PasteError, FIRST_RENDER_TIMEOUT_MS, MAX_SNAPSHOT_BYTES, MAX_WAIT_MS, QUIET_PERIOD_MS,
};

type SavedItemBytes = Vec<(String, Vec<u8>)>;

thread_local! {
    static ACTIVE_OWNER: RefCell<Option<Retained<VocaPasteboardOwner>>> = const { RefCell::new(None) };
}

fn snapshot_pasteboard_bytes(pb: &NSPasteboard) -> Vec<SavedItemBytes> {
    let mut saved = Vec::new();
    let Some(items) = pb.pasteboardItems() else {
        return saved;
    };
    let mut total_bytes = 0usize;
    for item in items.iter() {
        let types = item.types();
        let mut entries = Vec::new();
        for pb_type in types.iter() {
            let Some(data) = item.dataForType(&pb_type) else {
                continue;
            };
            let len = data.length();
            if total_bytes + len > MAX_SNAPSHOT_BYTES {
                continue;
            }
            total_bytes += len;
            entries.push((pb_type.to_string(), data.to_vec()));
        }
        if !entries.is_empty() {
            saved.push(entries);
        }
    }
    saved
}

fn restore_pasteboard_bytes(pb: &NSPasteboard, saved: &[SavedItemBytes]) {
    pb.clearContents();
    if saved.is_empty() {
        return;
    }
    let mut new_items: Vec<Retained<NSPasteboardItem>> = Vec::with_capacity(saved.len());
    for item in saved {
        let pb_item = NSPasteboardItem::new();
        for (pb_type, bytes) in item {
            let ns_type = NSString::from_str(pb_type);
            let ns_data = NSData::with_bytes(bytes);
            pb_item.setData_forType(&ns_data, &ns_type);
        }
        new_items.push(pb_item);
    }
    let writing: Vec<_> = new_items
        .iter()
        .map(|item| ProtocolObject::from_ref(&**item))
        .collect();
    let writing: Retained<NSArray<ProtocolObject<dyn NSPasteboardWriting>>> =
        NSArray::from_slice(&writing);
    let _ = pb.writeObjects(&writing);
}

pub struct OwnerIvars {
    text: Retained<NSString>,
    last_render_at: Arc<Mutex<Option<Instant>>>,
    injected_at: Arc<Mutex<Option<Instant>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VocaPasteboardOwner"]
    #[ivars = OwnerIvars]
    struct VocaPasteboardOwner;

    unsafe impl NSObjectProtocol for VocaPasteboardOwner {}

    unsafe impl NSPasteboardTypeOwner for VocaPasteboardOwner {
        #[unsafe(method(pasteboard:provideDataForType:))]
        fn pasteboard_provide_data_for_type(
            &self,
            pasteboard: &NSPasteboard,
            data_type: &NSString,
        ) {
            unsafe {
                if data_type.isEqualToString(NSPasteboardTypeString) {
                    pasteboard.setString_forType(&self.ivars().text, NSPasteboardTypeString);
                    let injection_started = self
                        .ivars()
                        .injected_at
                        .lock()
                        .ok()
                        .and_then(|g| *g)
                        .is_some();
                    if injection_started {
                        if let Ok(mut guard) = self.ivars().last_render_at.lock() {
                            *guard = Some(Instant::now());
                        }
                    }
                }
            }
        }
    }
);

impl VocaPasteboardOwner {
    fn new(
        mtm: MainThreadMarker,
        text: &str,
        last_render_at: Arc<Mutex<Option<Instant>>>,
        injected_at: Arc<Mutex<Option<Instant>>>,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>();
        let this = this.set_ivars(OwnerIvars {
            text: NSString::from_str(text),
            last_render_at,
            injected_at,
        });
        unsafe { msg_send![super(this), init] }
    }
}

fn run_on_main_thread_blocking<F, T>(app: &AppHandle, f: F) -> Result<T, PasteError>
where
    F: FnOnce(MainThreadMarker) -> Result<T, PasteError> + Send + 'static,
    T: Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let res = match MainThreadMarker::new() {
            Some(mtm) => f(mtm),
            None => Err(PasteError::Failed(
                "Tauri run_on_main_thread did not execute on macOS main thread".to_string(),
            )),
        };
        let _ = tx.send(res);
    })
    .map_err(|e| PasteError::Failed(format!("Failed to dispatch onto macOS main thread: {e}")))?;

    rx.recv()
        .map_err(|_| PasteError::Failed("macOS main-thread clipboard channel closed".to_string()))?
}

pub fn detect_foreground_app(app: &AppHandle) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread(move || {
        let name = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app_ref| app_ref.localizedName())
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty());
        let _ = tx.send(name);
    })
    .ok()?;
    rx.recv().ok().flatten()
}

pub fn paste_with_restore(app: &AppHandle, text: &str) -> Result<(), PasteError> {
    let text_owned = text.to_string();
    let last_render_at: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let injected_at: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
    let render_tracker = Arc::clone(&last_render_at);
    let injected_tracker = Arc::clone(&injected_at);

    let (saved, expected_change_count) = run_on_main_thread_blocking(app, move |mtm| {
        let pb = NSPasteboard::generalPasteboard();
        let saved = snapshot_pasteboard_bytes(&pb);
        let owner = VocaPasteboardOwner::new(mtm, &text_owned, render_tracker, injected_tracker);

        let transient = NSString::from_str("org.nspasteboard.TransientType");
        let concealed = NSString::from_str("org.nspasteboard.ConcealedType");
        let autogen = NSString::from_str("org.nspasteboard.AutoGeneratedType");
        let string_type = unsafe { NSPasteboardTypeString };

        let declared_types: Retained<NSArray<NSString>> =
            NSArray::from_slice(&[string_type, &*transient, &*concealed, &*autogen]);

        unsafe { pb.declareTypes_owner(&declared_types, Some(&*owner)) };
        let empty_data = NSData::new();
        pb.setData_forType(Some(&empty_data), &transient);
        pb.setData_forType(Some(&empty_data), &concealed);
        pb.setData_forType(Some(&empty_data), &autogen);

        let expected = pb.changeCount();
        ACTIVE_OWNER.with(|slot| {
            *slot.borrow_mut() = Some(owner);
        });
        Ok((saved, expected))
    })?;

    thread::sleep(Duration::from_millis(25));
    if let Ok(mut guard) = injected_at.lock() {
        *guard = Some(Instant::now());
    }
    let chord_res = send_paste_chord(app).map_err(PasteError::Failed);

    let started = Instant::now();
    loop {
        let changed = run_on_main_thread_blocking(app, move |_mtm| {
            let pb = NSPasteboard::generalPasteboard();
            Ok(pb.changeCount() != expected_change_count)
        })
        .unwrap_or(true);
        if changed {
            break;
        }

        let rendered_at = last_render_at.lock().ok().and_then(|g| *g);
        if let Some(t) = rendered_at {
            if t.elapsed() >= Duration::from_millis(QUIET_PERIOD_MS) {
                break;
            }
        } else if started.elapsed() >= Duration::from_millis(FIRST_RENDER_TIMEOUT_MS) {
            break;
        }
        if started.elapsed() >= Duration::from_millis(MAX_WAIT_MS) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }

    let _ = run_on_main_thread_blocking(app, move |_mtm| {
        ACTIVE_OWNER.with(|slot| {
            *slot.borrow_mut() = None;
        });
        let pb = NSPasteboard::generalPasteboard();
        if pb.changeCount() == expected_change_count {
            restore_pasteboard_bytes(&pb, &saved);
        }
        Ok(())
    });

    chord_res?;
    Ok(())
}
