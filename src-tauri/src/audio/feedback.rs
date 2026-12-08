use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

const START_CHIME_WAV: &[u8] = include_bytes!("../../resources/sounds/start.wav");
const STOP_CHIME_WAV: &[u8] = include_bytes!("../../resources/sounds/stop.wav");

pub fn play_chime_blocking(kind: &str, volume: f32) {
    let bytes: &'static [u8] = match kind {
        "stop" => STOP_CHIME_WAV,
        _ => START_CHIME_WAV,
    };
    let clamped = volume.clamp(0.0, 1.0);
    if clamped <= 0.01 {
        return;
    }

    let Ok((_stream, stream_handle)) = OutputStream::try_default() else {
        return;
    };
    let Ok(sink) = Sink::try_new(&stream_handle) else {
        return;
    };
    sink.set_volume(clamped);
    if let Ok(source) = Decoder::new(Cursor::new(bytes)) {
        sink.append(source);
        sink.sleep_until_end();
    }
}

pub fn play_chime(kind: &str, volume: f32) {
    let kind_owned = kind.to_string();
    let clamped = volume.clamp(0.0, 1.0);
    if clamped <= 0.01 {
        return;
    }

    let _ = std::thread::Builder::new()
        .name("voca-chime".to_string())
        .spawn(move || {
            play_chime_blocking(&kind_owned, clamped);
        });
}

pub fn play_wav_file(path: &Path, volume: f32) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Audio recording not found at {}", path.display()));
    }
    let path_owned = path.to_path_buf();
    let clamped = volume.clamp(0.0, 1.0);
    std::thread::Builder::new()
        .name("voca-replay".to_string())
        .spawn(move || {
            let Ok(file) = File::open(&path_owned) else {
                return;
            };
            let Ok((_stream, stream_handle)) = OutputStream::try_default() else {
                return;
            };
            let Ok(sink) = Sink::try_new(&stream_handle) else {
                return;
            };
            sink.set_volume(clamped);
            if let Ok(source) = Decoder::new(BufReader::new(file)) {
                sink.append(source);
                sink.sleep_until_end();
            }
        })
        .map_err(|e| format!("Failed to start audio playback: {e}"))?;
    Ok(())
}

/// Temporarily mutes system output during recording and restores the prior mute state on Drop
/// (no-op if the user already had output muted).
pub struct OutputMuteGuard {
    should_unmute_on_drop: bool,
}

impl OutputMuteGuard {
    pub fn engage() -> Option<Self> {
        #[cfg(windows)]
        {
            match windows_mute::snapshot_and_mute() {
                Ok(was_unmuted) => Some(Self {
                    should_unmute_on_drop: was_unmuted,
                }),
                Err(err) => {
                    log::warn!("Could not mute Windows output: {err}");
                    None
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            match macos_mute::snapshot_and_mute() {
                Ok(was_unmuted) => Some(Self {
                    should_unmute_on_drop: was_unmuted,
                }),
                Err(err) => {
                    log::warn!("Could not mute macOS output: {err}");
                    None
                }
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            None
        }
    }
}

impl Drop for OutputMuteGuard {
    fn drop(&mut self) {
        if !self.should_unmute_on_drop {
            return;
        }
        #[cfg(windows)]
        {
            let _ = windows_mute::set_output_mute(false);
        }
        #[cfg(target_os = "macos")]
        {
            let _ = macos_mute::set_output_mute(false);
        }
    }
}

#[cfg(windows)]
mod windows_mute {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };

    struct ComScope(bool);
    impl ComScope {
        fn enter() -> Self {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
                Self(hr.is_ok())
            }
        }
    }
    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    unsafe fn endpoint_volume() -> Result<IAudioEndpointVolume, String> {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator failed: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .map_err(|e| format!("GetDefaultAudioEndpoint failed: {e}"))?;
        device
            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioEndpointVolume failed: {e}"))
    }

    pub fn snapshot_and_mute() -> Result<bool, String> {
        let _com = ComScope::enter();
        unsafe {
            let vol = endpoint_volume()?;
            let already_muted = vol
                .GetMute()
                .map_err(|e| format!("GetMute failed: {e}"))?
                .as_bool();
            if already_muted {
                return Ok(false);
            }
            vol.SetMute(true, std::ptr::null())
                .map_err(|e| format!("SetMute(true) failed: {e}"))?;
            Ok(true)
        }
    }

    pub fn set_output_mute(muted: bool) -> Result<(), String> {
        let _com = ComScope::enter();
        unsafe {
            let vol = endpoint_volume()?;
            vol.SetMute(muted, std::ptr::null())
                .map_err(|e| format!("SetMute({muted}) failed: {e}"))
        }
    }
}

#[cfg(target_os = "macos")]
mod macos_mute {
    use std::process::Command;

    pub fn snapshot_and_mute() -> Result<bool, String> {
        let out = Command::new("osascript")
            .args(["-e", "output muted of (get volume settings)"])
            .output()
            .map_err(|e| e.to_string())?;
        let already_muted = String::from_utf8_lossy(&out.stdout).trim() == "true";
        if already_muted {
            return Ok(false);
        }
        set_output_mute(true)?;
        Ok(true)
    }

    pub fn set_output_mute(muted: bool) -> Result<(), String> {
        let script = if muted {
            "set volume with output muted"
        } else {
            "set volume without output muted"
        };
        Command::new("osascript")
            .args(["-e", script])
            .status()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
