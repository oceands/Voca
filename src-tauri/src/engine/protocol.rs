use serde::{de::DeserializeOwned, Deserialize, Serialize};
use specta::Type;
use std::io::{Read, Write};

pub const MAX_JSON_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_PCM_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub name: String,
    pub description: String,
    pub kind: String,
    pub memory_total: u64,
    pub memory_free: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LoadedModelInfo {
    pub arch: String,
    pub variant: String,
    pub backend: String,
    pub device_name: String,
    pub supports_streaming: bool,
    pub supports_translate: bool,
    pub supports_language_detect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkerRunConfig {
    pub language: Option<String>,
    #[serde(default)]
    pub preferred_languages: Vec<String>,
    pub translate: bool,
    pub temperature: f32,
    pub initial_prompt: String,
    pub custom_words: Vec<String>,
    pub smart_punctuation: bool,
    pub itn: bool,
}

impl Default for WorkerRunConfig {
    fn default() -> Self {
        Self {
            language: None,
            preferred_languages: Vec::new(),
            translate: false,
            temperature: 0.0,
            initial_prompt: String::new(),
            custom_words: Vec::new(),
            smart_punctuation: true,
            itn: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum WorkerRequest {
    Hello {
        list_devices: bool,
    },
    Load {
        path: String,
        backend: String,
        device: Option<String>,
        n_threads: i32,
    },
    Run {
        options: WorkerRunConfig,
    },
    StreamBegin {
        run: WorkerRunConfig,
        chunk_latency_ms: i32,
    },
    Feed,
    Finalize,
    StreamReset,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum WorkerResponse {
    Hello {
        devices: Vec<DeviceInfo>,
    },
    Loaded {
        info: LoadedModelInfo,
    },
    Transcript {
        text: String,
        language: Option<String>,
    },
    Fed {
        committed: String,
        tentative: String,
    },
    Finalized {
        text: String,
        language: Option<String>,
    },
    Ok,
    Error(String),
    BackendError(String),
}

pub fn write_frame<T: Serialize, W: Write>(
    writer: &mut W,
    msg: &T,
    pcm: &[f32],
) -> Result<(), String> {
    let json = serde_json::to_vec(msg).map_err(|e| format!("Failed to encode IPC JSON: {e}"))?;
    if json.len() > MAX_JSON_BYTES {
        return Err(format!(
            "IPC JSON payload exceeds cap ({} bytes)",
            json.len()
        ));
    }
    let pcm_bytes_len = pcm
        .len()
        .checked_mul(4)
        .ok_or_else(|| "PCM byte length overflow".to_string())?;
    if pcm_bytes_len > MAX_PCM_BYTES {
        return Err(format!(
            "IPC PCM payload exceeds cap ({pcm_bytes_len} bytes)"
        ));
    }

    let mut out = Vec::with_capacity(8 + json.len() + pcm_bytes_len);
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(pcm_bytes_len as u32).to_le_bytes());
    for &sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }

    writer
        .write_all(&out)
        .map_err(|e| format!("Failed writing IPC frame: {e}"))?;
    writer
        .flush()
        .map_err(|e| format!("Failed flushing IPC frame: {e}"))?;
    Ok(())
}

pub fn read_frame<T: DeserializeOwned, R: Read>(
    reader: &mut R,
) -> Result<Option<(T, Vec<f32>)>, String> {
    let mut len_buf = [0u8; 4];
    if read_exact_or_eof(reader, &mut len_buf)?.is_none() {
        return Ok(None);
    }

    let json_len = u32::from_le_bytes(len_buf) as usize;
    if json_len == 0 || json_len > MAX_JSON_BYTES {
        return Err(format!("Invalid IPC JSON length: {json_len}"));
    }

    let mut json_buf = vec![0u8; json_len];
    reader
        .read_exact(&mut json_buf)
        .map_err(|e| format!("Failed reading IPC JSON payload: {e}"))?;

    let mut pcm_len_buf = [0u8; 4];
    reader
        .read_exact(&mut pcm_len_buf)
        .map_err(|e| format!("Failed reading IPC PCM length: {e}"))?;

    let pcm_bytes_len = u32::from_le_bytes(pcm_len_buf) as usize;
    if pcm_bytes_len > MAX_PCM_BYTES || !pcm_bytes_len.is_multiple_of(4) {
        return Err(format!("Invalid IPC PCM length: {pcm_bytes_len}"));
    }

    let pcm = if pcm_bytes_len == 0 {
        Vec::new()
    } else {
        let mut raw_pcm = vec![0u8; pcm_bytes_len];
        reader
            .read_exact(&mut raw_pcm)
            .map_err(|e| format!("Failed reading IPC PCM payload: {e}"))?;
        raw_pcm
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect()
    };

    let msg =
        serde_json::from_slice::<T>(&json_buf).map_err(|e| format!("Invalid IPC JSON: {e}"))?;
    Ok(Some((msg, pcm)))
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> Result<Option<()>, String> {
    let mut offset = 0usize;
    while offset < buf.len() {
        match reader.read(&mut buf[offset..]) {
            Ok(0) => {
                if offset == 0 {
                    return Ok(None);
                }
                return Err("Unexpected EOF mid-header in IPC stream".to_string());
            }
            Ok(n) => offset += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("Failed reading IPC header: {e}")),
        }
    }
    Ok(Some(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn round_trips_frames_with_and_without_pcm_and_handles_eof() {
        let mut wire = Vec::new();
        let req1 = WorkerRequest::Load {
            path: "C:/models/small.gguf".to_string(),
            backend: "auto".to_string(),
            device: None,
            n_threads: 4,
        };
        write_frame(&mut wire, &req1, &[]).unwrap();

        let pcm = vec![0.25_f32, -0.5, 0.75, 0.0];
        let req2 = WorkerRequest::Feed;
        write_frame(&mut wire, &req2, &pcm).unwrap();

        let mut cursor = Cursor::new(wire);
        let (d1, p1) = read_frame::<WorkerRequest, _>(&mut cursor)
            .unwrap()
            .expect("first frame");
        assert!(matches!(d1, WorkerRequest::Load { .. }));
        assert!(p1.is_empty());

        let (d2, p2) = read_frame::<WorkerRequest, _>(&mut cursor)
            .unwrap()
            .expect("second frame");
        assert!(matches!(d2, WorkerRequest::Feed));
        assert_eq!(p2, pcm);

        assert!(read_frame::<WorkerRequest, _>(&mut cursor)
            .unwrap()
            .is_none());
    }
}
