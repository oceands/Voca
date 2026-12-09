use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub struct PermissionStatus {
    pub microphone: String,
    pub accessibility: String,
}

#[cfg(target_os = "macos")]
fn macos_microphone_raw_status() -> isize {
    use objc2::msg_send;
    use objc2::runtime::AnyClass;
    use objc2_foundation::NSString;

    #[link(name = "AVFoundation", kind = "framework")]
    extern "C" {}

    let Some(cls) = AnyClass::get(c"AVCaptureDevice") else {
        return -1;
    };
    let media_type = NSString::from_str("soun");
    unsafe { msg_send![cls, authorizationStatusForMediaType: &*media_type] }
}

#[cfg(target_os = "macos")]
fn macos_microphone_status() -> String {
    match macos_microphone_raw_status() {
        3 => "granted".to_string(),
        1 | 2 => "denied".to_string(),
        _ => "unknown".to_string(),
    }
}

#[cfg(not(target_os = "macos"))]
fn default_microphone_status() -> String {
    use cpal::traits::HostTrait;

    if cpal::default_host().default_input_device().is_some() {
        "granted".to_string()
    } else {
        "unknown".to_string()
    }
}

pub fn get_status() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        let accessibility = if handy_keys::check_accessibility() {
            "granted"
        } else {
            "denied"
        };
        PermissionStatus {
            microphone: macos_microphone_status(),
            accessibility: accessibility.to_string(),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        PermissionStatus {
            microphone: default_microphone_status(),
            accessibility: "notApplicable".to_string(),
        }
    }
}

pub fn open_accessibility_settings() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        handy_keys::open_accessibility_settings().map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(())
    }
}

pub fn request_microphone_permission() -> Result<String, String> {
    #[cfg(target_os = "macos")]
    {
        use std::sync::{mpsc, Arc, Mutex, PoisonError};
        use std::time::Duration;

        use block2::RcBlock;
        use objc2::msg_send;
        use objc2::runtime::{AnyClass, Bool};
        use objc2_foundation::NSString;

        match macos_microphone_raw_status() {
            3 => Ok("granted".to_string()),
            1 | 2 => {
                let _ = std::process::Command::new("open")
                    .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
                    .status();
                Ok(macos_microphone_status())
            }
            0 => {
                let Some(cls) = AnyClass::get(c"AVCaptureDevice") else {
                    return Ok(macos_microphone_status());
                };
                let (tx, rx) = mpsc::channel::<bool>();
                let tx_slot = Arc::new(Mutex::new(Some(tx)));
                let block = RcBlock::new(move |granted: Bool| {
                    let mut guard = tx_slot.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(sender) = guard.take() {
                        let _ = sender.send(granted.as_bool());
                    }
                });
                let media_type = NSString::from_str("soun");
                unsafe {
                    let _: () = msg_send![
                        cls,
                        requestAccessForMediaType: &*media_type,
                        completionHandler: &*block
                    ];
                }
                match rx.recv_timeout(Duration::from_secs(60)) {
                    Ok(true) => Ok("granted".to_string()),
                    Ok(false) => Ok("denied".to_string()),
                    Err(_) => Ok(macos_microphone_status()),
                }
            }
            _ => Ok("unknown".to_string()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(default_microphone_status())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_status_serializes_camel_case_and_platform_accessibility() {
        let status = get_status();
        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("\"microphone\""));
        assert!(json.contains("\"accessibility\""));
        #[cfg(not(target_os = "macos"))]
        assert_eq!(status.accessibility, "notApplicable");
    }
}
