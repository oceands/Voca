use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

use crate::managers::history::DictationEntry;
use crate::notices::AppNotice;
use crate::settings::AppSettings;

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://pipeline-state")]
pub struct PipelineStateEvent(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://pipeline-error")]
pub struct PipelineErrorEvent(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://audio-levels")]
pub struct AudioLevelsEvent(pub Vec<f32>);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "voca://stream-text")]
pub struct StreamTextEvent {
    pub committed: String,
    pub tentative: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://dictation-complete")]
pub struct DictationCompletedEvent(pub DictationEntry);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "voca://model-download-progress")]
pub struct DownloadProgressEvent {
    pub model_id: String,
    pub progress: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub file_index: u32,
    pub file_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://notices-changed")]
pub struct NoticesUpdatedEvent(pub Vec<AppNotice>);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://theme-changed")]
pub struct ThemeChangedEvent(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://settings-changed")]
pub struct SettingsChangedEvent(pub AppSettings);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://model-unloaded")]
pub struct ModelUnloadedEvent(pub Option<String>);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://shortcut-recording-preview")]
pub struct ShortcutRecordingPreviewEvent(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "voca://shortcut-recorded")]
pub struct ShortcutRecordedEvent(pub String);

#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "voca://shortcut-key-monitor")]
pub struct ShortcutKeyMonitorEvent {
    pub pressed_keys: Vec<String>,
    pub matched: bool,
}
