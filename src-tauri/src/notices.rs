use chrono::Utc;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::{Mutex, PoisonError};
use tauri::AppHandle;
use tauri_specta::Event;

use crate::events::NoticesUpdatedEvent;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub enum NoticeCode {
    MicrophoneSilent,
    MicrophoneUnavailable,
    MicPermissionDenied,
    ModelMissing,
    ModelLoadFailed,
    TranscriptionFailed,
    PasteBlockedByAdmin,
    PasteFallbackClipboard,
    ShortcutRegistrationFailed,
    PermissionRequired,
    SettingsRecovered,
    DownloadFailed,
    PolishFallback,
    EngineCrash,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub enum NoticeLevel {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub enum NoticeSource {
    Dictation,
    Model,
    Shortcut,
    Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppNotice {
    pub code: NoticeCode,
    pub level: NoticeLevel,
    pub source: NoticeSource,
    #[serde(default)]
    pub detail: Option<String>,
    pub created_at: String,
}

impl AppNotice {
    pub fn new(
        code: NoticeCode,
        level: NoticeLevel,
        source: NoticeSource,
        detail: Option<String>,
    ) -> Self {
        Self {
            code,
            level,
            source,
            detail: detail
                .map(|d| d.trim().to_string())
                .filter(|d| !d.is_empty()),
            created_at: Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Default)]
pub struct NoticeCenter {
    active: Mutex<Vec<AppNotice>>,
}

impl NoticeCenter {
    pub fn new() -> Self {
        Self {
            active: Mutex::new(Vec::new()),
        }
    }

    pub fn list(&self) -> Vec<AppNotice> {
        self.active
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set(&self, app: Option<&AppHandle>, notice: AppNotice) {
        let snapshot = {
            let mut guard = self.active.lock().unwrap_or_else(PoisonError::into_inner);
            guard.retain(|existing| existing.source != notice.source);
            guard.push(notice);
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = NoticesUpdatedEvent(snapshot).emit(app_handle);
            crate::platform::tray::refresh_tray(app_handle, None);
        }
    }

    pub fn clear(&self, app: Option<&AppHandle>, source: NoticeSource) {
        let snapshot = {
            let mut guard = self.active.lock().unwrap_or_else(PoisonError::into_inner);
            let before = guard.len();
            guard.retain(|existing| existing.source != source);
            if guard.len() == before {
                return;
            }
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = NoticesUpdatedEvent(snapshot).emit(app_handle);
            crate::platform::tray::refresh_tray(app_handle, None);
        }
    }

    pub fn clear_matching(&self, app: Option<&AppHandle>, source: NoticeSource, code: NoticeCode) {
        let snapshot = {
            let mut guard = self.active.lock().unwrap_or_else(PoisonError::into_inner);
            let before = guard.len();
            guard.retain(|existing| !(existing.source == source && existing.code == code));
            if guard.len() == before {
                return;
            }
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = NoticesUpdatedEvent(snapshot).emit(app_handle);
            crate::platform::tray::refresh_tray(app_handle, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_notice_per_source_and_clears() {
        let center = NoticeCenter::new();
        center.set(
            None,
            AppNotice::new(
                NoticeCode::ModelMissing,
                NoticeLevel::Error,
                NoticeSource::Model,
                Some("whisper-small".to_string()),
            ),
        );
        center.set(
            None,
            AppNotice::new(
                NoticeCode::MicrophoneUnavailable,
                NoticeLevel::Error,
                NoticeSource::Dictation,
                Some("No input device".to_string()),
            ),
        );
        center.set(
            None,
            AppNotice::new(
                NoticeCode::ModelLoadFailed,
                NoticeLevel::Error,
                NoticeSource::Model,
                Some("GGUF load error".to_string()),
            ),
        );

        let all = center.list();
        assert_eq!(all.len(), 2);
        assert!(all
            .iter()
            .any(|n| n.source == NoticeSource::Model && n.code == NoticeCode::ModelLoadFailed));

        center.clear(None, NoticeSource::Dictation);
        assert_eq!(center.list().len(), 1);

        // Stale dismissal for ModelMissing must not clear ModelLoadFailed
        center.clear_matching(None, NoticeSource::Model, NoticeCode::ModelMissing);
        assert_eq!(center.list().len(), 1);

        // Matching dismissal clears it
        center.clear_matching(None, NoticeSource::Model, NoticeCode::ModelLoadFailed);
        assert!(center.list().is_empty());
    }
}
