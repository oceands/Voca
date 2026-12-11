use std::fmt;
use std::sync::{Mutex, OnceLock};

pub const MAX_SNAPSHOT_BYTES: usize = 64 * 1024 * 1024;
pub const QUIET_PERIOD_MS: u64 = 200;
pub const FIRST_RENDER_TIMEOUT_MS: u64 = 1_200;
pub const MAX_WAIT_MS: u64 = 8_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteError {
    #[cfg(any(windows, test))]
    BlockedByAdmin(String),
    Failed(String),
}

impl fmt::Display for PasteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(any(windows, test))]
            PasteError::BlockedByAdmin(msg) => f.write_str(msg),
            PasteError::Failed(msg) => f.write_str(msg),
        }
    }
}

static PASTE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

pub fn serialize_paste<F, T>(f: F) -> T
where
    F: FnOnce() -> T,
{
    let lock = PASTE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f()
}
