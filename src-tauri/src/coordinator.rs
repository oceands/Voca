use crate::history::DictationEntry;
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::Instant;
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

const PRESS_DEBOUNCE_MS: u128 = 30;
const SMART_HOLD_THRESHOLD_MS: u128 = 300;
const HOLD_SHORT_TAP_CANCEL_MS: u128 = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordinatorStage {
    Idle,
    Recording { started_at: Instant, toggled: bool },
    Processing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinatorAction {
    StartRecording,
    StopAndTranscribe,
    CancelRecording,
}

#[derive(Debug)]
pub struct CoordinatorCore {
    stage: CoordinatorStage,
    last_press_at: Option<Instant>,
}

impl CoordinatorCore {
    pub fn new() -> Self {
        Self {
            stage: CoordinatorStage::Idle,
            last_press_at: None,
        }
    }

    #[cfg(test)]
    pub fn stage(&self) -> &CoordinatorStage {
        &self.stage
    }

    pub fn is_busy(&self) -> bool {
        !matches!(self.stage, CoordinatorStage::Idle)
    }

    pub fn on_shortcut_pressed(&mut self, at: Instant, behavior: &str) -> Option<CoordinatorAction> {
        if let Some(prev) = self.last_press_at {
            if at.saturating_duration_since(prev).as_millis() < PRESS_DEBOUNCE_MS {
                return None;
            }
        }
        self.last_press_at = Some(at);

        match self.stage {
            CoordinatorStage::Idle => {
                self.stage = CoordinatorStage::Recording {
                    started_at: at,
                    toggled: behavior == "toggle",
                };
                Some(CoordinatorAction::StartRecording)
            }
            CoordinatorStage::Recording { .. } => {
                self.stage = CoordinatorStage::Processing;
                Some(CoordinatorAction::StopAndTranscribe)
            }
            CoordinatorStage::Processing => None,
        }
    }

    pub fn on_shortcut_released(
        &mut self,
        at: Instant,
        behavior: &str,
        cancel_on_short_tap: bool,
    ) -> Option<CoordinatorAction> {
        let CoordinatorStage::Recording { started_at, .. } = self.stage else {
            return None;
        };

        let held_ms = at.saturating_duration_since(started_at).as_millis();
        match behavior {
            "hold" => {
                if cancel_on_short_tap && held_ms < HOLD_SHORT_TAP_CANCEL_MS {
                    self.stage = CoordinatorStage::Idle;
                    Some(CoordinatorAction::CancelRecording)
                } else {
                    self.stage = CoordinatorStage::Processing;
                    Some(CoordinatorAction::StopAndTranscribe)
                }
            }
            "smart" => {
                if held_ms >= SMART_HOLD_THRESHOLD_MS {
                    self.stage = CoordinatorStage::Processing;
                    Some(CoordinatorAction::StopAndTranscribe)
                } else {
                    self.stage = CoordinatorStage::Recording {
                        started_at,
                        toggled: true,
                    };
                    None
                }
            }
            _ => None, // "toggle": stay recording until next press
        }
    }

    pub fn on_toggle(&mut self, at: Instant) -> Option<CoordinatorAction> {
        match self.stage {
            CoordinatorStage::Idle => {
                self.stage = CoordinatorStage::Recording {
                    started_at: at,
                    toggled: true,
                };
                Some(CoordinatorAction::StartRecording)
            }
            CoordinatorStage::Recording { .. } => {
                self.stage = CoordinatorStage::Processing;
                Some(CoordinatorAction::StopAndTranscribe)
            }
            CoordinatorStage::Processing => None,
        }
    }

    pub fn on_manual_start(&mut self, at: Instant) -> Option<CoordinatorAction> {
        if matches!(self.stage, CoordinatorStage::Idle) {
            self.stage = CoordinatorStage::Recording {
                started_at: at,
                toggled: true,
            };
            Some(CoordinatorAction::StartRecording)
        } else {
            None
        }
    }

    pub fn on_manual_stop(&mut self) -> Option<CoordinatorAction> {
        if matches!(self.stage, CoordinatorStage::Recording { .. }) {
            self.stage = CoordinatorStage::Processing;
            Some(CoordinatorAction::StopAndTranscribe)
        } else {
            None
        }
    }

    pub fn on_cancel(&mut self) -> Option<CoordinatorAction> {
        if matches!(self.stage, CoordinatorStage::Recording { .. }) {
            self.stage = CoordinatorStage::Idle;
            Some(CoordinatorAction::CancelRecording)
        } else {
            None
        }
    }

    pub fn on_start_failed(&mut self) {
        if matches!(self.stage, CoordinatorStage::Recording { .. }) {
            self.stage = CoordinatorStage::Idle;
        }
    }

    pub fn on_processing_finished(&mut self) {
        if matches!(self.stage, CoordinatorStage::Processing) {
            self.stage = CoordinatorStage::Idle;
        }
    }
}

enum CoordinatorCmd {
    ShortcutPressed {
        at: Instant,
    },
    ShortcutReleased {
        at: Instant,
    },
    Toggle {
        at: Instant,
    },
    ManualStart {
        at: Instant,
        reply: oneshot::Sender<Result<(), String>>,
    },
    ManualStop {
        reply: oneshot::Sender<Result<Option<DictationEntry>, String>>,
    },
    Cancel,
    ProcessingFinished,
}

#[derive(Default)]
pub struct DictationCoordinator {
    tx: Mutex<Option<mpsc::Sender<CoordinatorCmd>>>,
    core_busy: std::sync::atomic::AtomicBool,
}

impl DictationCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_busy(&self) -> bool {
        self.core_busy.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn start(&self, app: AppHandle) {
        let Ok(mut guard) = self.tx.lock() else {
            return;
        };
        if guard.is_some() {
            return;
        }

        let (tx, rx) = mpsc::channel::<CoordinatorCmd>();
        *guard = Some(tx);

        let _ = thread::Builder::new()
            .name("voca-coordinator".to_string())
            .spawn(move || {
                let mut core = CoordinatorCore::new();
                while let Ok(cmd) = rx.recv() {
                    let state = app.state::<crate::VocaState>();
                    let cfg = state.current_settings();
                    let behavior = cfg.general.shortcut_behavior.as_str();
                    let cancel_short_tap = cfg.general.cancel_on_short_tap;

                    match cmd {
                        CoordinatorCmd::ShortcutPressed { at } => {
                            if let Some(action) = core.on_shortcut_pressed(at, behavior) {
                                dispatch_action(&app, &mut core, action);
                            }
                        }
                        CoordinatorCmd::ShortcutReleased { at } => {
                            if let Some(action) =
                                core.on_shortcut_released(at, behavior, cancel_short_tap)
                            {
                                dispatch_action(&app, &mut core, action);
                            }
                        }
                        CoordinatorCmd::Toggle { at } => {
                            if let Some(action) = core.on_toggle(at) {
                                dispatch_action(&app, &mut core, action);
                            }
                        }
                        CoordinatorCmd::ManualStart { at, reply } => {
                            if let Some(CoordinatorAction::StartRecording) =
                                core.on_manual_start(at)
                            {
                                let res = crate::start_recording_internal(&app);
                                if res.is_err() {
                                    core.on_start_failed();
                                }
                                let _ = reply.send(res);
                            } else {
                                let _ = reply.send(Ok(()));
                            }
                        }
                        CoordinatorCmd::ManualStop { reply } => {
                            if let Some(CoordinatorAction::StopAndTranscribe) =
                                core.on_manual_stop()
                            {
                                let app_clone = app.clone();
                                tauri::async_runtime::spawn(async move {
                                    let res = crate::stop_and_transcribe_internal(app_clone.clone())
                                        .await;
                                    let st = app_clone.state::<crate::VocaState>();
                                    st.coordinator.notify_processing_finished();
                                    let _ = reply.send(res);
                                });
                            } else {
                                let _ = reply.send(Ok(None));
                            }
                        }
                        CoordinatorCmd::Cancel => {
                            if let Some(action) = core.on_cancel() {
                                dispatch_action(&app, &mut core, action);
                            }
                        }
                        CoordinatorCmd::ProcessingFinished => {
                            core.on_processing_finished();
                        }
                    }

                    state
                        .coordinator
                        .core_busy
                        .store(core.is_busy(), std::sync::atomic::Ordering::Relaxed);
                }
            });
    }

    pub fn shortcut_pressed(&self) {
        let at = Instant::now();
        self.send(CoordinatorCmd::ShortcutPressed { at });
    }

    pub fn shortcut_released(&self) {
        let at = Instant::now();
        self.send(CoordinatorCmd::ShortcutReleased { at });
    }

    pub fn toggle(&self) {
        let at = Instant::now();
        self.send(CoordinatorCmd::Toggle { at });
    }

    pub async fn manual_start(&self) -> Result<(), String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        let at = Instant::now();
        if !self.send(CoordinatorCmd::ManualStart { at, reply: reply_tx }) {
            return Err("Dictation coordinator is not running".to_string());
        }
        reply_rx
            .await
            .map_err(|_| "Dictation coordinator dropped start request".to_string())?
    }

    pub async fn manual_stop(&self) -> Result<Option<DictationEntry>, String> {
        let (reply_tx, reply_rx) = oneshot::channel();
        if !self.send(CoordinatorCmd::ManualStop { reply: reply_tx }) {
            return Err("Dictation coordinator is not running".to_string());
        }
        reply_rx
            .await
            .map_err(|_| "Dictation coordinator dropped stop request".to_string())?
    }

    pub fn cancel(&self) {
        self.send(CoordinatorCmd::Cancel);
    }

    pub fn notify_processing_finished(&self) {
        self.send(CoordinatorCmd::ProcessingFinished);
    }

    fn send(&self, cmd: CoordinatorCmd) -> bool {
        if let Ok(guard) = self.tx.lock() {
            if let Some(tx) = guard.as_ref() {
                return tx.send(cmd).is_ok();
            }
        }
        false
    }
}

fn dispatch_action(app: &AppHandle, core: &mut CoordinatorCore, action: CoordinatorAction) {
    match action {
        CoordinatorAction::StartRecording => {
            if let Err(err) = crate::start_recording_internal(app) {
                log::warn!("Start recording failed: {err}");
                core.on_start_failed();
            }
        }
        CoordinatorAction::StopAndTranscribe => {
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::stop_and_transcribe_internal(app_clone.clone()).await;
                let st = app_clone.state::<crate::VocaState>();
                st.coordinator.notify_processing_finished();
            });
        }
        CoordinatorAction::CancelRecording => {
            crate::cancel_recording_internal(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn smart_mode_distinguishes_tap_and_hold() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "smart"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_shortcut_released(t0 + Duration::from_millis(120), "smart", true),
            None
        );
        assert!(matches!(
            core.stage(),
            CoordinatorStage::Recording { toggled: true, .. }
        ));
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(500), "smart"),
            Some(CoordinatorAction::StopAndTranscribe)
        );
        assert_eq!(core.stage(), &CoordinatorStage::Processing);

        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(600), "smart"),
            None
        );
        core.on_processing_finished();
        assert_eq!(core.stage(), &CoordinatorStage::Idle);

        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(
            core.on_shortcut_pressed(t1, "smart"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_shortcut_released(t1 + Duration::from_millis(450), "smart", true),
            Some(CoordinatorAction::StopAndTranscribe)
        );
    }

    #[test]
    fn hold_mode_short_tap_cancels_when_enabled() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "hold"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_shortcut_released(t0 + Duration::from_millis(100), "hold", true),
            Some(CoordinatorAction::CancelRecording)
        );
        assert_eq!(core.stage(), &CoordinatorStage::Idle);
    }

    #[test]
    fn press_debounce_ignores_rapid_bounce() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "toggle"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(10), "toggle"),
            None
        );
    }

    #[test]
    fn toggle_cycles_idle_recording_processing() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(core.on_toggle(t0), Some(CoordinatorAction::StartRecording));
        assert_eq!(
            core.on_toggle(t0 + Duration::from_millis(200)),
            Some(CoordinatorAction::StopAndTranscribe)
        );
        assert_eq!(core.on_toggle(t0 + Duration::from_millis(300)), None);
        core.on_processing_finished();
        assert_eq!(core.stage(), &CoordinatorStage::Idle);
    }
}
