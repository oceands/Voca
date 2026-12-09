use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

use crate::managers::history::DictationEntry;
use crate::pipeline::DictationPipeline;
use crate::settings::SettingsManager;

const PRESS_DEBOUNCE: Duration = Duration::from_millis(30);
const RELEASE_GRACE: Duration = Duration::from_millis(50);
const SMART_HOLD_THRESHOLD: Duration = Duration::from_millis(300);
const HOLD_SHORT_TAP_CANCEL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordinatorStage {
    Idle,
    Starting {
        started_at: Instant,
        pending_toggle: bool,
        ptt_held: bool,
    },
    Listening {
        started_at: Instant,
        toggled: bool,
    },
    Stopping {
        pending_press: bool,
        ptt_held: bool,
    },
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
    last_release_at: Option<Instant>,
}

impl Default for CoordinatorCore {
    fn default() -> Self {
        Self::new()
    }
}

impl CoordinatorCore {
    pub fn new() -> Self {
        Self {
            stage: CoordinatorStage::Idle,
            last_press_at: None,
            last_release_at: None,
        }
    }

    #[cfg(test)]
    pub fn stage(&self) -> &CoordinatorStage {
        &self.stage
    }

    pub fn is_busy(&self) -> bool {
        !matches!(self.stage, CoordinatorStage::Idle)
    }

    pub fn on_shortcut_pressed(
        &mut self,
        at: Instant,
        _behavior: &str,
    ) -> Option<CoordinatorAction> {
        if let Some(prev) = self.last_press_at {
            if at.saturating_duration_since(prev) < PRESS_DEBOUNCE {
                return None;
            }
        }
        if matches!(self.stage, CoordinatorStage::Idle) {
            if let Some(rel) = self.last_release_at {
                if at.saturating_duration_since(rel) < RELEASE_GRACE {
                    return None;
                }
            }
        }
        self.last_press_at = Some(at);

        match &mut self.stage {
            CoordinatorStage::Idle => {
                self.stage = CoordinatorStage::Starting {
                    started_at: at,
                    pending_toggle: false,
                    ptt_held: true,
                };
                Some(CoordinatorAction::StartRecording)
            }
            CoordinatorStage::Starting {
                pending_toggle,
                ptt_held,
                ..
            } => {
                *pending_toggle = !*pending_toggle;
                *ptt_held = true;
                None
            }
            CoordinatorStage::Listening { .. } => {
                self.stage = CoordinatorStage::Stopping {
                    pending_press: false,
                    ptt_held: true,
                };
                Some(CoordinatorAction::StopAndTranscribe)
            }
            CoordinatorStage::Stopping {
                pending_press,
                ptt_held,
            } => {
                *pending_press = !*pending_press;
                *ptt_held = true;
                None
            }
        }
    }

    pub fn on_shortcut_released(
        &mut self,
        at: Instant,
        behavior: &str,
        cancel_on_short_tap: bool,
    ) -> Option<CoordinatorAction> {
        self.last_release_at = Some(at);

        match &mut self.stage {
            CoordinatorStage::Idle => None,
            CoordinatorStage::Starting { ptt_held, .. } => {
                *ptt_held = false;
                None
            }
            CoordinatorStage::Stopping { ptt_held, .. } => {
                *ptt_held = false;
                None
            }
            CoordinatorStage::Listening { started_at, .. } => {
                let held = at.saturating_duration_since(*started_at);
                match behavior {
                    "hold" => {
                        if cancel_on_short_tap && held < HOLD_SHORT_TAP_CANCEL {
                            self.stage = CoordinatorStage::Idle;
                            Some(CoordinatorAction::CancelRecording)
                        } else {
                            self.stage = CoordinatorStage::Stopping {
                                pending_press: false,
                                ptt_held: false,
                            };
                            Some(CoordinatorAction::StopAndTranscribe)
                        }
                    }
                    "smart" => {
                        if held >= SMART_HOLD_THRESHOLD {
                            self.stage = CoordinatorStage::Stopping {
                                pending_press: false,
                                ptt_held: false,
                            };
                            Some(CoordinatorAction::StopAndTranscribe)
                        } else {
                            let st = *started_at;
                            self.stage = CoordinatorStage::Listening {
                                started_at: st,
                                toggled: true,
                            };
                            None
                        }
                    }
                    _ => None, // "toggle": stay listening until next press
                }
            }
        }
    }

    pub fn on_start_completed(
        &mut self,
        at: Instant,
        behavior: &str,
        cancel_on_short_tap: bool,
        ok: bool,
    ) -> Option<CoordinatorAction> {
        let CoordinatorStage::Starting {
            started_at,
            pending_toggle,
            ptt_held,
        } = self.stage
        else {
            return None;
        };

        if !ok {
            self.stage = CoordinatorStage::Idle;
            return None;
        }

        if behavior == "hold" && !ptt_held {
            let held = at.saturating_duration_since(started_at);
            if cancel_on_short_tap && held < HOLD_SHORT_TAP_CANCEL {
                self.stage = CoordinatorStage::Idle;
                return Some(CoordinatorAction::CancelRecording);
            }
            self.stage = CoordinatorStage::Stopping {
                pending_press: false,
                ptt_held: false,
            };
            return Some(CoordinatorAction::StopAndTranscribe);
        }

        if pending_toggle {
            self.stage = CoordinatorStage::Stopping {
                pending_press: false,
                ptt_held,
            };
            return Some(CoordinatorAction::StopAndTranscribe);
        }

        let toggled = match behavior {
            "toggle" => true,
            "smart" => !ptt_held,
            _ => false,
        };
        self.stage = CoordinatorStage::Listening {
            started_at,
            toggled,
        };
        None
    }

    pub fn on_toggle(&mut self, at: Instant) -> Option<CoordinatorAction> {
        match &mut self.stage {
            CoordinatorStage::Idle => {
                self.stage = CoordinatorStage::Starting {
                    started_at: at,
                    pending_toggle: false,
                    ptt_held: false,
                };
                Some(CoordinatorAction::StartRecording)
            }
            CoordinatorStage::Starting { pending_toggle, .. } => {
                *pending_toggle = !*pending_toggle;
                None
            }
            CoordinatorStage::Listening { .. } => {
                self.stage = CoordinatorStage::Stopping {
                    pending_press: false,
                    ptt_held: false,
                };
                Some(CoordinatorAction::StopAndTranscribe)
            }
            CoordinatorStage::Stopping { pending_press, .. } => {
                *pending_press = !*pending_press;
                None
            }
        }
    }

    pub fn on_manual_start(&mut self, at: Instant) -> Option<CoordinatorAction> {
        if matches!(self.stage, CoordinatorStage::Idle) {
            self.stage = CoordinatorStage::Starting {
                started_at: at,
                pending_toggle: false,
                ptt_held: false,
            };
            Some(CoordinatorAction::StartRecording)
        } else {
            None
        }
    }

    pub fn on_manual_stop(&mut self) -> Option<CoordinatorAction> {
        match self.stage {
            CoordinatorStage::Listening { .. } => {
                self.stage = CoordinatorStage::Stopping {
                    pending_press: false,
                    ptt_held: false,
                };
                Some(CoordinatorAction::StopAndTranscribe)
            }
            CoordinatorStage::Starting {
                ref mut pending_toggle,
                ..
            } => {
                *pending_toggle = true;
                None
            }
            _ => None,
        }
    }

    pub fn on_cancel(&mut self) -> Option<CoordinatorAction> {
        match self.stage {
            CoordinatorStage::Listening { .. } | CoordinatorStage::Starting { .. } => {
                self.stage = CoordinatorStage::Idle;
                Some(CoordinatorAction::CancelRecording)
            }
            _ => None,
        }
    }

    pub fn on_processing_finished(
        &mut self,
        at: Instant,
        behavior: &str,
    ) -> Option<CoordinatorAction> {
        let CoordinatorStage::Stopping {
            pending_press,
            ptt_held,
        } = self.stage
        else {
            return None;
        };

        let should_restart = if behavior == "hold" {
            ptt_held
        } else {
            pending_press
        };

        if should_restart {
            self.last_press_at = Some(at);
            self.stage = CoordinatorStage::Starting {
                started_at: at,
                pending_toggle: false,
                ptt_held,
            };
            Some(CoordinatorAction::StartRecording)
        } else {
            self.stage = CoordinatorStage::Idle;
            None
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
    StartCompleted {
        at: Instant,
        ok: bool,
        err: Option<String>,
    },
    ManualStart {
        at: Instant,
        reply: oneshot::Sender<Result<(), String>>,
    },
    ManualStop {
        reply: oneshot::Sender<Result<Option<DictationEntry>, String>>,
    },
    Cancel,
    ProcessingFinished {
        at: Instant,
    },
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
        let mut guard = self.tx.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_some() {
            return;
        }

        let (tx, rx) = mpsc::channel::<CoordinatorCmd>();
        *guard = Some(tx);

        let _ = thread::Builder::new()
            .name("voca-coordinator".to_string())
            .spawn(move || {
                let mut core = CoordinatorCore::new();
                let mut pending_manual_start_replies: Vec<oneshot::Sender<Result<(), String>>> =
                    Vec::new();

                while let Ok(cmd) = rx.recv() {
                    let settings_mgr = app.state::<Arc<SettingsManager>>();
                    let coord = app.state::<Arc<DictationCoordinator>>();
                    let cfg = settings_mgr.snapshot();
                    let behavior = cfg.general.shortcut_behavior.as_str();
                    let cancel_short_tap = cfg.general.cancel_on_short_tap;

                    match cmd {
                        CoordinatorCmd::ShortcutPressed { at } => {
                            if let Some(action) = core.on_shortcut_pressed(at, behavior) {
                                dispatch_action(&app, action);
                            }
                        }
                        CoordinatorCmd::ShortcutReleased { at } => {
                            if let Some(action) =
                                core.on_shortcut_released(at, behavior, cancel_short_tap)
                            {
                                dispatch_action(&app, action);
                            }
                        }
                        CoordinatorCmd::Toggle { at } => {
                            if let Some(action) = core.on_toggle(at) {
                                dispatch_action(&app, action);
                            }
                        }
                        CoordinatorCmd::StartCompleted { at, ok, err } => {
                            let res = if ok {
                                Ok(())
                            } else {
                                Err(err.unwrap_or_else(|| "Failed to start recording".to_string()))
                            };
                            for reply in pending_manual_start_replies.drain(..) {
                                let _ = reply.send(res.clone());
                            }
                            if let Some(follow_up) =
                                core.on_start_completed(at, behavior, cancel_short_tap, ok)
                            {
                                dispatch_action(&app, follow_up);
                            }
                        }
                        CoordinatorCmd::ManualStart { at, reply } => {
                            if let Some(CoordinatorAction::StartRecording) =
                                core.on_manual_start(at)
                            {
                                pending_manual_start_replies.push(reply);
                                dispatch_action(&app, CoordinatorAction::StartRecording);
                            } else {
                                let _ = reply.send(Ok(()));
                            }
                        }
                        CoordinatorCmd::ManualStop { reply } => {
                            if let Some(CoordinatorAction::StopAndTranscribe) =
                                core.on_manual_stop()
                            {
                                spawn_stop_and_transcribe(&app, Some(reply));
                            } else {
                                let _ = reply.send(Ok(None));
                            }
                        }
                        CoordinatorCmd::Cancel => {
                            for reply in pending_manual_start_replies.drain(..) {
                                let _ = reply.send(Err("Recording cancelled".to_string()));
                            }
                            if let Some(action) = core.on_cancel() {
                                dispatch_action(&app, action);
                            }
                        }
                        CoordinatorCmd::ProcessingFinished { at } => {
                            if let Some(next_action) = core.on_processing_finished(at, behavior) {
                                dispatch_action(&app, next_action);
                            }
                        }
                    }

                    coord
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
        if !self.send(CoordinatorCmd::ManualStart {
            at,
            reply: reply_tx,
        }) {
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

    pub fn notify_start_completed(&self, ok: bool, err: Option<String>) {
        self.send(CoordinatorCmd::StartCompleted {
            at: Instant::now(),
            ok,
            err,
        });
    }

    pub fn notify_processing_finished(&self) {
        self.send(CoordinatorCmd::ProcessingFinished { at: Instant::now() });
    }

    fn send(&self, cmd: CoordinatorCmd) -> bool {
        let guard = self.tx.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = guard.as_ref() {
            return tx.send(cmd).is_ok();
        }
        false
    }
}

fn spawn_stop_and_transcribe(
    app: &AppHandle,
    reply: Option<oneshot::Sender<Result<Option<DictationEntry>, String>>>,
) {
    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        let pipeline = app_clone.state::<Arc<DictationPipeline>>();
        let res = pipeline.stop_and_transcribe(&app_clone).await;
        let coord = app_clone.state::<Arc<DictationCoordinator>>();
        coord.notify_processing_finished();
        if let Some(tx) = reply {
            let _ = tx.send(res);
        }
    });
}

fn dispatch_action(app: &AppHandle, action: CoordinatorAction) {
    match action {
        CoordinatorAction::StartRecording => {
            let app_clone = app.clone();
            tauri::async_runtime::spawn(async move {
                let res = tauri::async_runtime::spawn_blocking({
                    let app_inner = app_clone.clone();
                    move || {
                        let pipeline = app_inner.state::<Arc<DictationPipeline>>();
                        pipeline.start_recording(&app_inner)
                    }
                })
                .await
                .map_err(|e| format!("Start recording task failed: {e}"))
                .and_then(|inner| inner);

                let coord = app_clone.state::<Arc<DictationCoordinator>>();
                match res {
                    Ok(()) => coord.notify_start_completed(true, None),
                    Err(err) => {
                        log::warn!("Start recording failed: {err}");
                        coord.notify_start_completed(false, Some(err));
                    }
                }
            });
        }
        CoordinatorAction::StopAndTranscribe => {
            spawn_stop_and_transcribe(app, None);
        }
        CoordinatorAction::CancelRecording => {
            let app_clone = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let pipeline = app_clone.state::<Arc<DictationPipeline>>();
                pipeline.cancel_recording(&app_clone);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_mode_distinguishes_tap_and_hold() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "smart"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_start_completed(t0 + Duration::from_millis(10), "smart", true, true),
            None
        );
        assert_eq!(
            core.on_shortcut_released(t0 + Duration::from_millis(120), "smart", true),
            None
        );
        assert!(matches!(
            core.stage(),
            CoordinatorStage::Listening { toggled: true, .. }
        ));
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(500), "smart"),
            Some(CoordinatorAction::StopAndTranscribe)
        );
        assert!(matches!(core.stage(), CoordinatorStage::Stopping { .. }));

        assert_eq!(
            core.on_processing_finished(t0 + Duration::from_millis(700), "smart"),
            None
        );
        assert_eq!(core.stage(), &CoordinatorStage::Idle);

        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(
            core.on_shortcut_pressed(t1, "smart"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_start_completed(t1 + Duration::from_millis(10), "smart", true, true),
            None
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
            core.on_start_completed(t0 + Duration::from_millis(10), "hold", true, true),
            None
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
    fn toggle_pending_press_parity_during_starting_and_stopping() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(core.on_toggle(t0), Some(CoordinatorAction::StartRecording));

        // 1 toggle while Starting -> queues deferred Stop once start finishes
        assert_eq!(core.on_toggle(t0 + Duration::from_millis(10)), None);
        assert_eq!(
            core.on_start_completed(t0 + Duration::from_millis(30), "toggle", true, true),
            Some(CoordinatorAction::StopAndTranscribe)
        );

        // 2 presses while Stopping -> parity cancels out (stays Idle after finish)
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(60), "toggle"),
            None
        );
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(120), "toggle"),
            None
        );
        assert_eq!(
            core.on_processing_finished(t0 + Duration::from_millis(200), "toggle"),
            None
        );
        assert_eq!(core.stage(), &CoordinatorStage::Idle);

        // Single press while Stopping -> restarts on finish
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_secs(1), "toggle"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_start_completed(t0 + Duration::from_millis(1020), "toggle", true, true),
            None
        );
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(1200), "toggle"),
            Some(CoordinatorAction::StopAndTranscribe)
        );
        assert_eq!(
            core.on_shortcut_pressed(t0 + Duration::from_millis(1260), "toggle"),
            None
        );
        assert_eq!(
            core.on_processing_finished(t0 + Duration::from_millis(1400), "toggle"),
            Some(CoordinatorAction::StartRecording)
        );
    }

    #[test]
    fn ptt_release_during_starting_triggers_deferred_stop_or_cancel() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "hold"),
            Some(CoordinatorAction::StartRecording)
        );
        // Released while mic is still opening (Starting)
        assert_eq!(
            core.on_shortcut_released(t0 + Duration::from_millis(20), "hold", false),
            None
        );
        assert_eq!(
            core.on_start_completed(t0 + Duration::from_millis(40), "hold", false, true),
            Some(CoordinatorAction::StopAndTranscribe)
        );
    }

    #[test]
    fn release_grace_suppresses_bounce_within_50ms_and_allows_after() {
        let mut core = CoordinatorCore::new();
        let t0 = Instant::now();
        assert_eq!(
            core.on_shortcut_pressed(t0, "hold"),
            Some(CoordinatorAction::StartRecording)
        );
        assert_eq!(
            core.on_start_completed(t0 + Duration::from_millis(10), "hold", true, true),
            None
        );
        let rel = t0 + Duration::from_millis(100);
        assert_eq!(
            core.on_shortcut_released(rel, "hold", true),
            Some(CoordinatorAction::CancelRecording)
        );
        assert_eq!(core.stage(), &CoordinatorStage::Idle);

        // Press within 50ms of release is suppressed
        assert_eq!(
            core.on_shortcut_pressed(rel + Duration::from_millis(35), "hold"),
            None
        );
        // Press after 50ms grace succeeds
        assert_eq!(
            core.on_shortcut_pressed(rel + Duration::from_millis(55), "hold"),
            Some(CoordinatorAction::StartRecording)
        );
    }
}
