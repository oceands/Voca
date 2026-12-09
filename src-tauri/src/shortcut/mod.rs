pub mod keys;

use std::collections::HashSet;
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use handy_keys::{Hotkey, KeyEvent, KeyboardListener};
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::events::{ShortcutRecordedEvent, ShortcutRecordingPreviewEvent};
use crate::notices::{AppNotice, NoticeCenter, NoticeCode, NoticeLevel, NoticeSource};
use crate::pipeline::DictationCoordinator;
use keys::{format_hotkey, parse_shortcut_string};

enum ShortcutCmd {
    SetTranscribe(String),
    SetCancelActive(Option<String>),
    StartRecording,
    StopRecording,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ShortcutOutput {
    TranscribePressed,
    TranscribeReleased,
    CancelPressed,
    RecordingPreview(String),
    RecordingCommitted(String),
}

#[derive(Debug, Default)]
struct ShortcutStateMachine {
    transcribe_hotkey: Option<Hotkey>,
    cancel_hotkey: Option<Hotkey>,
    transcribe_pressed: bool,
    recording: bool,
    recording_saw_first_event: bool,
    keyed: Option<Hotkey>,
    modifier_only: Option<Hotkey>,
}

impl ShortcutStateMachine {
    fn sync_blocking_set(&self, blocking: &Arc<Mutex<HashSet<Hotkey>>>) {
        let mut guard = blocking.lock().unwrap_or_else(PoisonError::into_inner);
        guard.clear();
        if !self.recording {
            if let Some(hk) = self.transcribe_hotkey {
                guard.insert(hk);
            }
            if let Some(hk) = self.cancel_hotkey {
                guard.insert(hk);
            }
        }
    }

    fn start_recording(&mut self) {
        self.recording = true;
        self.recording_saw_first_event = false;
        self.keyed = None;
        self.modifier_only = None;
        self.transcribe_pressed = false;
    }

    fn stop_recording(&mut self) {
        self.recording = false;
        self.recording_saw_first_event = false;
        self.keyed = None;
        self.modifier_only = None;
        self.transcribe_pressed = false;
    }

    fn handle_key_event(&mut self, event: &KeyEvent) -> Vec<ShortcutOutput> {
        let mut out = Vec::new();

        if self.recording {
            if !self.recording_saw_first_event {
                self.recording_saw_first_event = true;
                log::info!(
                    "Shortcut recording received first key event (key={:?}, mods={}, down={})",
                    event.key,
                    event.modifiers,
                    event.is_key_down
                );
            }

            if event.is_key_down {
                if let Ok(hk) = event.as_hotkey() {
                    if hk.key.is_some() {
                        self.keyed = Some(hk);
                        out.push(ShortcutOutput::RecordingPreview(format_hotkey(&hk)));
                    } else if self.keyed.is_none() {
                        let should_replace = self
                            .modifier_only
                            .map(|prev| {
                                hk.modifiers.bits().count_ones()
                                    >= prev.modifiers.bits().count_ones()
                            })
                            .unwrap_or(true);
                        if should_replace {
                            self.modifier_only = Some(hk);
                        }
                        if let Some(best) = self.modifier_only {
                            out.push(ShortcutOutput::RecordingPreview(format_hotkey(&best)));
                        }
                    }
                }
            } else if event.key.is_some() {
                if let Some(hk) = self.keyed.take() {
                    self.modifier_only = None;
                    out.push(ShortcutOutput::RecordingCommitted(format_hotkey(&hk)));
                }
            } else if event.key.is_none() && event.modifiers.is_empty() && self.keyed.is_none() {
                if let Some(hk) = self.modifier_only.take() {
                    out.push(ShortcutOutput::RecordingCommitted(format_hotkey(&hk)));
                }
            }
            return out;
        }

        if event.is_key_down {
            if let Some(hk) = self.transcribe_hotkey {
                if !self.transcribe_pressed
                    && hk.modifiers.matches(event.modifiers)
                    && hk.key == event.key
                {
                    self.transcribe_pressed = true;
                    out.push(ShortcutOutput::TranscribePressed);
                }
            }
            if let Some(hk) = self.cancel_hotkey {
                if hk.modifiers.matches(event.modifiers) && hk.key == event.key {
                    out.push(ShortcutOutput::CancelPressed);
                }
            }
        } else if self.transcribe_pressed {
            if let Some(hk) = self.transcribe_hotkey {
                let released_match = (event.key.is_some() && hk.key == event.key)
                    || (event.key.is_none() && !hk.modifiers.matches(event.modifiers));
                if released_match {
                    self.transcribe_pressed = false;
                    out.push(ShortcutOutput::TranscribeReleased);
                }
            } else {
                self.transcribe_pressed = false;
            }
        }

        out
    }
}

pub struct ShortcutManager {
    cmd_tx: Mutex<Option<mpsc::Sender<ShortcutCmd>>>,
}

impl Default for ShortcutManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ShortcutManager {
    pub fn new() -> Self {
        Self {
            cmd_tx: Mutex::new(None),
        }
    }

    pub fn start(&self, app: AppHandle, initial_transcribe: String) {
        let mut guard = self.cmd_tx.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_some() {
            return;
        }

        let (tx, rx) = mpsc::channel::<ShortcutCmd>();
        *guard = Some(tx);

        let _ = thread::Builder::new()
            .name("voca-shortcuts".to_string())
            .spawn(move || {
                run_hotkey_loop(app, rx, initial_transcribe);
            });
    }

    pub fn set_transcribe_shortcut(&self, shortcut: String) {
        let guard = self.cmd_tx.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(ShortcutCmd::SetTranscribe(shortcut));
        }
    }

    pub fn set_cancel_shortcut_active(&self, shortcut: Option<String>) {
        let guard = self.cmd_tx.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(ShortcutCmd::SetCancelActive(shortcut));
        }
    }

    pub fn start_recording_shortcut(&self, _app: AppHandle) -> Result<(), String> {
        let guard = self.cmd_tx.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = guard
            .as_ref()
            .ok_or_else(|| "Shortcut listener thread is not running".to_string())?;
        tx.send(ShortcutCmd::StartRecording)
            .map_err(|_| "Shortcut listener thread stopped".to_string())
    }

    pub fn stop_recording_shortcut(&self) {
        let guard = self.cmd_tx.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(tx) = guard.as_ref() {
            let _ = tx.send(ShortcutCmd::StopRecording);
        }
    }
}

fn parse_and_notify_transcribe(app: &AppHandle, shortcut_str: &str) -> Option<Hotkey> {
    let notices = app.state::<Arc<NoticeCenter>>();
    match parse_shortcut_string(shortcut_str) {
        Ok(hk) => {
            log::info!("Registered global shortcut '{shortcut_str}'");
            notices.clear(Some(app), NoticeSource::Shortcut);
            Some(hk)
        }
        Err(msg) => {
            log::warn!("{msg}");
            notices.set(
                Some(app),
                AppNotice::new(
                    NoticeCode::ShortcutRegistrationFailed,
                    NoticeLevel::Warning,
                    NoticeSource::Shortcut,
                    Some(msg),
                ),
            );
            None
        }
    }
}

fn parse_cancel_hotkey(transcribe: Option<Hotkey>, cancel_str: Option<&str>) -> Option<Hotkey> {
    let raw = cancel_str?;
    let cancel_hk = parse_shortcut_string(raw).ok()?;
    if transcribe == Some(cancel_hk) {
        return None;
    }
    Some(cancel_hk)
}

fn run_hotkey_loop(app: AppHandle, rx: mpsc::Receiver<ShortcutCmd>, initial_transcribe: String) {
    let blocking_hotkeys: Arc<Mutex<HashSet<Hotkey>>> = Arc::new(Mutex::new(HashSet::new()));
    let listener = match KeyboardListener::new_with_blocking(Arc::clone(&blocking_hotkeys))
        .or_else(|_| KeyboardListener::new())
    {
        Ok(l) => l,
        Err(err) => {
            let msg = format!("{err}");
            log::warn!("Global shortcuts could not start ({msg})");
            app.state::<Arc<NoticeCenter>>().set(
                Some(&app),
                AppNotice::new(
                    NoticeCode::ShortcutRegistrationFailed,
                    NoticeLevel::Warning,
                    NoticeSource::Shortcut,
                    Some(msg),
                ),
            );
            return;
        }
    };

    let mut machine = ShortcutStateMachine::default();
    let mut transcribe_str = initial_transcribe;
    let mut cancel_str: Option<String> = None;

    machine.transcribe_hotkey = parse_and_notify_transcribe(&app, &transcribe_str);
    machine.sync_blocking_set(&blocking_hotkeys);

    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                ShortcutCmd::SetTranscribe(next) => {
                    transcribe_str = next;
                    machine.transcribe_hotkey = parse_and_notify_transcribe(&app, &transcribe_str);
                    machine.cancel_hotkey =
                        parse_cancel_hotkey(machine.transcribe_hotkey, cancel_str.as_deref());
                    machine.transcribe_pressed = false;
                    machine.sync_blocking_set(&blocking_hotkeys);
                }
                ShortcutCmd::SetCancelActive(next) => {
                    cancel_str = next;
                    machine.cancel_hotkey =
                        parse_cancel_hotkey(machine.transcribe_hotkey, cancel_str.as_deref());
                    machine.sync_blocking_set(&blocking_hotkeys);
                }
                ShortcutCmd::StartRecording => {
                    log::info!("Shortcut recording started");
                    machine.start_recording();
                    machine.sync_blocking_set(&blocking_hotkeys);
                }
                ShortcutCmd::StopRecording => {
                    machine.stop_recording();
                    machine.sync_blocking_set(&blocking_hotkeys);
                }
            }
        }

        match listener.recv_timeout(Duration::from_millis(15)) {
            Ok(event) => {
                for output in machine.handle_key_event(&event) {
                    let coord = app.state::<Arc<DictationCoordinator>>();
                    match output {
                        ShortcutOutput::TranscribePressed => coord.shortcut_pressed(),
                        ShortcutOutput::TranscribeReleased => coord.shortcut_released(),
                        ShortcutOutput::CancelPressed => coord.cancel(),
                        ShortcutOutput::RecordingPreview(combo) => {
                            let _ = ShortcutRecordingPreviewEvent(combo).emit(&app);
                        }
                        ShortcutOutput::RecordingCommitted(combo) => {
                            log::info!("Shortcut recorded: '{combo}'");
                            let _ = ShortcutRecordedEvent(combo).emit(&app);
                        }
                    }
                }
            }
            Err(handy_keys::Error::Timeout) => {}
            Err(handy_keys::Error::EventLoopNotRunning) => {
                log::warn!("KeyboardListener event loop stopped unexpectedly");
                break;
            }
            Err(err) => {
                log::warn!("KeyboardListener recv error: {err}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use handy_keys::{Key, Modifiers};

    fn key_event(modifiers: Modifiers, key: Option<Key>, is_key_down: bool) -> KeyEvent {
        KeyEvent {
            modifiers,
            key,
            is_key_down,
            changed_modifier: None,
        }
    }

    #[test]
    fn records_modifier_only_right_alt_on_release() {
        let mut machine = ShortcutStateMachine::default();
        let blocking = Arc::new(Mutex::new(HashSet::new()));
        machine.transcribe_hotkey = Some(parse_shortcut_string("Ctrl+Space").unwrap());
        machine.start_recording();
        machine.sync_blocking_set(&blocking);
        assert!(blocking.lock().unwrap().is_empty());

        let down = key_event(Modifiers::OPT_RIGHT, None, true);
        let out_down = machine.handle_key_event(&down);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            out_down,
            vec![ShortcutOutput::RecordingPreview("Right Alt".to_string())]
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            out_down,
            vec![ShortcutOutput::RecordingPreview("Right Option".to_string())]
        );

        let up = key_event(Modifiers::empty(), None, false);
        let out_up = machine.handle_key_event(&up);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            out_up,
            vec![ShortcutOutput::RecordingCommitted("Right Alt".to_string())]
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            out_up,
            vec![ShortcutOutput::RecordingCommitted(
                "Right Option".to_string()
            )]
        );
    }

    #[test]
    fn records_keyed_combo_ctrl_alt_space_on_key_up() {
        let mut machine = ShortcutStateMachine::default();
        machine.start_recording();

        let ctrl_down = key_event(Modifiers::CTRL_LEFT, None, true);
        assert_eq!(
            machine.handle_key_event(&ctrl_down),
            vec![ShortcutOutput::RecordingPreview("Left Ctrl".to_string())]
        );

        let ctrl_alt_down = key_event(Modifiers::CTRL_LEFT | Modifiers::OPT_LEFT, None, true);
        let out_ca = machine.handle_key_event(&ctrl_alt_down);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            out_ca,
            vec![ShortcutOutput::RecordingPreview(
                "Left Ctrl+Left Alt".to_string()
            )]
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            out_ca,
            vec![ShortcutOutput::RecordingPreview(
                "Left Ctrl+Left Option".to_string()
            )]
        );

        let space_down = key_event(
            Modifiers::CTRL_LEFT | Modifiers::OPT_LEFT,
            Some(Key::Space),
            true,
        );
        let out_sd = machine.handle_key_event(&space_down);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            out_sd,
            vec![ShortcutOutput::RecordingPreview(
                "Left Ctrl+Left Alt+Space".to_string()
            )]
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            out_sd,
            vec![ShortcutOutput::RecordingPreview(
                "Left Ctrl+Left Option+Space".to_string()
            )]
        );

        let space_up = key_event(
            Modifiers::CTRL_LEFT | Modifiers::OPT_LEFT,
            Some(Key::Space),
            false,
        );
        let out_su = machine.handle_key_event(&space_up);
        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            out_su,
            vec![ShortcutOutput::RecordingCommitted(
                "Left Ctrl+Left Alt+Space".to_string()
            )]
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            out_su,
            vec![ShortcutOutput::RecordingCommitted(
                "Left Ctrl+Left Option+Space".to_string()
            )]
        );
    }

    #[test]
    fn matches_normal_mode_press_and_release_for_right_alt_and_ctrl_alt_space() {
        let mut machine = ShortcutStateMachine::default();
        machine.transcribe_hotkey = Some(parse_shortcut_string("Right Alt").unwrap());

        assert_eq!(
            machine.handle_key_event(&key_event(Modifiers::OPT_RIGHT, None, true)),
            vec![ShortcutOutput::TranscribePressed]
        );
        // Key repeat must not double-trigger
        assert!(machine
            .handle_key_event(&key_event(Modifiers::OPT_RIGHT, None, true))
            .is_empty());
        assert_eq!(
            machine.handle_key_event(&key_event(Modifiers::empty(), None, false)),
            vec![ShortcutOutput::TranscribeReleased]
        );

        // Keyed combo Ctrl+Alt+Space
        machine.transcribe_hotkey = Some(parse_shortcut_string("Ctrl+Alt+Space").unwrap());
        assert_eq!(
            machine.handle_key_event(&key_event(
                Modifiers::CTRL_LEFT | Modifiers::OPT_LEFT,
                Some(Key::Space),
                true
            )),
            vec![ShortcutOutput::TranscribePressed]
        );
        assert_eq!(
            machine.handle_key_event(&key_event(
                Modifiers::CTRL_LEFT | Modifiers::OPT_LEFT,
                Some(Key::Space),
                false
            )),
            vec![ShortcutOutput::TranscribeReleased]
        );
    }
}
