use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::events::ModelUnloadedEvent;
use crate::managers::{AudioManager, TranscriptionManager};
use crate::pipeline::{DictationCoordinator, DictationPipeline};
use crate::settings::SettingsManager;

pub fn spawn_idle_unload_watcher(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("voca-idle-unload".to_string())
        .spawn(move || loop {
            thread::sleep(Duration::from_secs(15));
            let settings_mgr = app.state::<Arc<SettingsManager>>();
            let audio_mgr = app.state::<Arc<AudioManager>>();
            let transcription_mgr = app.state::<Arc<TranscriptionManager>>();
            let coord = app.state::<Arc<DictationCoordinator>>();
            let pipeline = app.state::<Arc<DictationPipeline>>();

            audio_mgr.release_idle_mic();

            if audio_mgr.is_recording() || coord.is_busy() {
                continue;
            }
            if !transcription_mgr.is_any_loaded() {
                continue;
            }
            let cfg = settings_mgr.snapshot();
            let Some(timeout) = cfg.unload_timeout() else {
                continue;
            };
            let idle_for = pipeline.idle_elapsed();
            if idle_for >= timeout {
                log::info!(
                    "Unloading active model after {:?} idle (policy {})",
                    idle_for,
                    cfg.advanced.unload_model_policy
                );
                let prev = transcription_mgr.unload_all();
                let _ = ModelUnloadedEvent(prev).emit(&app);
            }
        });
}
