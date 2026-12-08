use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NoticeCode {
    NoMicrophone,
    MicPermissionDenied,
    MicrophoneSilent,
    ModelMissing,
    ModelLoadFailed,
    TranscriptionFailed,
    PasteBlockedAdmin,
    PasteFailed,
    PostProcessFailed,
    ShortcutConflict,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NoticeLevel {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NoticeSource {
    Dictation,
    Model,
    Shortcut,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppNotice {
    pub code: NoticeCode,
    pub level: NoticeLevel,
    pub source: NoticeSource,
    pub message: String,
    pub created_at: String,
}

impl AppNotice {
    pub fn new(
        code: NoticeCode,
        level: NoticeLevel,
        source: NoticeSource,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            level,
            source,
            message: message.into(),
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
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn set(&self, app: Option<&AppHandle>, notice: AppNotice) {
        let snapshot = {
            let Ok(mut guard) = self.active.lock() else {
                return;
            };
            guard.retain(|existing| existing.source != notice.source);
            guard.push(notice);
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = app_handle.emit("voca://notices-changed", snapshot);
            crate::tray::refresh_tray(app_handle, None);
        }
    }

    pub fn clear(&self, app: Option<&AppHandle>, source: NoticeSource) {
        let snapshot = {
            let Ok(mut guard) = self.active.lock() else {
                return;
            };
            let before = guard.len();
            guard.retain(|existing| existing.source != source);
            if guard.len() == before {
                return;
            }
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = app_handle.emit("voca://notices-changed", snapshot);
            crate::tray::refresh_tray(app_handle, None);
        }
    }

    pub fn clear_matching(&self, app: Option<&AppHandle>, source: NoticeSource, code: NoticeCode) {
        let snapshot = {
            let Ok(mut guard) = self.active.lock() else {
                return;
            };
            let before = guard.len();
            guard.retain(|existing| !(existing.source == source && existing.code == code));
            if guard.len() == before {
                return;
            }
            guard.clone()
        };

        if let Some(app_handle) = app {
            let _ = app_handle.emit("voca://notices-changed", snapshot);
            crate::tray::refresh_tray(app_handle, None);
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
                "First model error",
            ),
        );
        center.set(
            None,
            AppNotice::new(
                NoticeCode::NoMicrophone,
                NoticeLevel::Error,
                NoticeSource::Dictation,
                "Mic error",
            ),
        );
        center.set(
            None,
            AppNotice::new(
                NoticeCode::ModelLoadFailed,
                NoticeLevel::Error,
                NoticeSource::Model,
                "Replaced model error",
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
