use futures_util::StreamExt;
use reqwest::header::RANGE;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

const REGISTRY_JSON: &str = include_str!("../../models-registry.json");
const CONNECT_TIMEOUT_SECS: u64 = 15;
const CHUNK_STALL_TIMEOUT_SECS: u64 = 60;

#[derive(Default)]
pub struct DownloadCancel {
    flag: AtomicBool,
    notify: Notify,
}

impl DownloadCancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

#[derive(Clone)]
pub struct DownloadHandle {
    pub cancel: Arc<DownloadCancel>,
    pub done: Arc<Notify>,
}

impl DownloadHandle {
    pub fn new() -> Self {
        Self {
            cancel: Arc::new(DownloadCancel::new()),
            done: Arc::new(Notify::new()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryFile {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRegistryEntry {
    pub id: String,
    #[allow(dead_code)]
    pub repo: String,
    #[allow(dead_code)]
    pub engine: String,
    #[allow(dead_code)]
    pub runtime_ready: bool,
    #[serde(default)]
    pub live_preview: bool,
    #[serde(default)]
    #[allow(dead_code)]
    pub license: Option<String>,
    pub files: Vec<RegistryFile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VadSpec {
    pub id: String,
    pub file_name: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRegistry {
    #[allow(dead_code)]
    pub version: u32,
    pub vad: VadSpec,
    pub models: Vec<ModelRegistryEntry>,
}

static REGISTRY: OnceLock<ModelRegistry> = OnceLock::new();

pub fn registry() -> &'static ModelRegistry {
    REGISTRY.get_or_init(|| {
        serde_json::from_str(REGISTRY_JSON).expect("models-registry.json must be valid JSON")
    })
}

pub fn all_models() -> &'static [ModelRegistryEntry] {
    &registry().models
}

pub fn model_spec(model_id: &str) -> Option<&'static ModelRegistryEntry> {
    registry().models.iter().find(|m| m.id == model_id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressPayload {
    pub model_id: String,
    pub progress: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
}

pub fn part_path_for(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

/// Checks if a model has all its required weights present and non-empty on disk.
pub fn is_model_installed(models_dir: &Path, model_id: &str) -> bool {
    let dir = models_dir.join(model_id);
    if !dir.is_dir() {
        return false;
    }

    if let Some(entry) = model_spec(model_id) {
        let all_listed_present = !entry.files.is_empty()
            && entry.files.iter().all(|f| {
                let path = dir.join(&f.name);
                path.is_file() && path.metadata().map(|m| m.len() > 0).unwrap_or(false)
            });
        if all_listed_present {
            return true;
        }
        return has_non_empty_weights(&dir);
    }

    has_non_empty_weights(&dir)
}

/// Returns true if a model has a non-empty `.part` download waiting to resume.
pub fn has_partial_download(models_dir: &Path, model_id: &str) -> bool {
    if is_model_installed(models_dir, model_id) {
        return false;
    }
    let dir = models_dir.join(model_id);
    if !dir.is_dir() {
        return false;
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("part")
                && p.metadata().map(|m| m.len() > 0).unwrap_or(false)
            {
                return true;
            }
        }
    }
    false
}

pub fn list_partial_models(models_dir: &Path) -> Vec<String> {
    all_models()
        .iter()
        .filter(|spec| has_partial_download(models_dir, &spec.id))
        .map(|spec| spec.id.clone())
        .collect()
}

fn has_non_empty_weights(dir: &Path) -> bool {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_weights = matches!(
                p.extension().and_then(|e| e.to_str()),
                Some("gguf" | "bin")
            );
            if is_weights && p.metadata().map(|m| m.len() > 0).unwrap_or(false) {
                return true;
            }
        }
    }
    false
}

/// Resolves the primary `.gguf` (or legacy `.bin`) weights file for a model directory.
pub fn resolve_model_file(models_dir: &Path, model_id: &str) -> Option<PathBuf> {
    let dir = models_dir.join(model_id);
    if let Some(entry) = model_spec(model_id) {
        for f in &entry.files {
            if f.name.ends_with(".gguf") || f.name.ends_with(".bin") {
                let candidate = dir.join(&f.name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    if dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if matches!(p.extension().and_then(|e| e.to_str()), Some("gguf" | "bin"))
                    && p.metadata().map(|m| m.len() > 0).unwrap_or(false)
                {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn vad_model_path(models_dir: &Path) -> PathBuf {
    models_dir.join("vad").join(&registry().vad.file_name)
}

pub async fn ensure_silero_vad(app: &AppHandle, models_dir: &Path) -> Result<PathBuf, String> {
    let target = vad_model_path(models_dir);
    if target.is_file() && target.metadata().map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(target);
    }
    let vad = &registry().vad;
    let cancel = Arc::new(DownloadCancel::new());
    download_single_file(app, &vad.id, &vad.url, &target, None, cancel, 0, 1).await?;
    let size = target.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = app.emit(
        "voca://model-download-progress",
        DownloadProgressPayload {
            model_id: vad.id.clone(),
            progress: 100,
            downloaded_bytes: size,
            total_bytes: size,
        },
    );
    Ok(target)
}

pub async fn download_model_files(
    app: &AppHandle,
    model_id: &str,
    models_dir: &Path,
    cancel: Arc<DownloadCancel>,
) -> Result<(), String> {
    let spec = model_spec(model_id).ok_or_else(|| {
        format!("Model '{model_id}' is not registered in models-registry.json.")
    })?;

    let model_dir = models_dir.join(model_id);
    fs::create_dir_all(&model_dir).map_err(|e| e.to_string())?;

    let total_files = spec.files.len().max(1);
    let mut cumulative_bytes: u64 = 0;

    for (idx, file_spec) in spec.files.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err("Download cancelled (partial progress saved)".to_string());
        }

        let dest = model_dir.join(&file_spec.name);
        if dest.is_file() && dest.metadata().map(|m| m.len() > 0).unwrap_or(false) {
            if let Some(expected_sha) = file_spec.sha256.as_deref() {
                if verify_file_sha256_async(&dest, expected_sha).await.is_ok() {
                    cumulative_bytes += dest.metadata().map(|m| m.len()).unwrap_or(0);
                    continue;
                }
                let _ = fs::remove_file(&dest);
            } else {
                cumulative_bytes += dest.metadata().map(|m| m.len()).unwrap_or(0);
                continue;
            }
        }

        let downloaded = download_single_file(
            app,
            model_id,
            &file_spec.url,
            &dest,
            file_spec.sha256.as_deref(),
            Arc::clone(&cancel),
            idx,
            total_files,
        )
        .await?;
        cumulative_bytes += downloaded;
    }

    let _ = app.emit(
        "voca://model-download-progress",
        DownloadProgressPayload {
            model_id: model_id.to_string(),
            progress: 100,
            downloaded_bytes: cumulative_bytes,
            total_bytes: cumulative_bytes,
        },
    );

    Ok(())
}

pub fn verify_file_sha256(path: &Path, expected_hex: &str) -> Result<(), String> {
    let mut file = fs::File::open(path).map_err(|e| format!("Checksum open failed: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Checksum read failed: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = format!("{:x}", hasher.finalize());
    let expected = expected_hex.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {}: expected {expected}, got {actual}",
            path.display()
        ));
    }
    Ok(())
}

async fn verify_file_sha256_async(path: &Path, expected_hex: &str) -> Result<(), String> {
    let p = path.to_path_buf();
    let expected = expected_hex.to_string();
    tokio::task::spawn_blocking(move || verify_file_sha256(&p, &expected))
        .await
        .map_err(|e| format!("Checksum task failed: {e}"))?
}

/// Parses HTTP `Content-Range: bytes <start>-<end>/<total|*>` returning `(start, Option<total>)`.
pub fn parse_content_range(header_val: Option<&str>) -> Option<(u64, Option<u64>)> {
    let val = header_val?.trim();
    let rest = val.strip_prefix("bytes ")?;
    let (range_part, total_part) = rest.split_once('/')?;
    let (start_str, _end_str) = range_part.split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let total = match total_part.trim() {
        "*" => None,
        n => Some(n.parse::<u64>().ok()?),
    };
    Some((start, total))
}

async fn download_single_file(
    app: &AppHandle,
    model_id: &str,
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    cancel: Arc<DownloadCancel>,
    file_index: usize,
    total_files: usize,
) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let part_path = part_path_for(dest);
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .user_agent("Voca/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let mut attempt = 0u8;
    let (response, resuming_from, content_range_total) = loop {
        attempt += 1;
        let existing_len = part_path.metadata().map(|m| m.len()).unwrap_or(0);

        let mut req = client.get(url);
        if existing_len > 0 {
            req = req.header(RANGE, format!("bytes={existing_len}-"));
        }

        let resp = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                return Err("Download cancelled (partial progress saved)".to_string());
            }
            res = req.send() => {
                res.map_err(|e| format!("Network request failed: {e}"))?
            }
        };

        if resp.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            if let Some(expected_sha) = expected_sha256 {
                if part_path.is_file()
                    && verify_file_sha256_async(&part_path, expected_sha).await.is_ok()
                {
                    if dest.exists() {
                        let _ = fs::remove_file(dest);
                    }
                    fs::rename(&part_path, dest).map_err(|e| e.to_string())?;
                    return Ok(dest.metadata().map(|m| m.len()).unwrap_or(existing_len));
                }
            }
            let _ = fs::remove_file(&part_path);
            if attempt == 1 {
                continue;
            }
            return Err(format!("Download failed with HTTP 416 for {url}"));
        }

        if !resp.status().is_success() {
            return Err(format!("Download failed with HTTP {} for {url}", resp.status()));
        }

        if resp.status() == StatusCode::PARTIAL_CONTENT {
            let parsed = parse_content_range(
                resp.headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok()),
            );
            match parsed {
                Some((start, total)) if start == existing_len => {
                    break (resp, existing_len, total);
                }
                _ => {
                    let _ = fs::remove_file(&part_path);
                    if attempt == 1 {
                        continue;
                    }
                    return Err("Server returned mismatched Content-Range for partial resume".to_string());
                }
            }
        }

        break (resp, 0, None);
    };

    let content_len = response.content_length().unwrap_or(0);
    let total_bytes = content_range_total.unwrap_or_else(|| {
        if content_len > 0 {
            resuming_from + content_len
        } else {
            0
        }
    });

    let mut file = if resuming_from > 0 {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&part_path)
            .map_err(|e| e.to_string())?
    } else {
        fs::File::create(&part_path).map_err(|e| e.to_string())?
    };

    let mut stream = response.bytes_stream();
    let mut downloaded: u64 = resuming_from;
    let mut last_pct: i16 = -1;

    loop {
        let next_chunk = tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                let _ = file.flush();
                return Err("Download cancelled (partial progress saved)".to_string());
            }
            chunk_timeout = tokio::time::timeout(
                Duration::from_secs(CHUNK_STALL_TIMEOUT_SECS),
                stream.next(),
            ) => {
                match chunk_timeout {
                    Ok(opt) => opt,
                    Err(_) => {
                        let _ = file.flush();
                        return Err(format!(
                            "Download stalled for {CHUNK_STALL_TIMEOUT_SECS}s; click Download again to resume."
                        ));
                    }
                }
            }
        };

        let Some(chunk_res) = next_chunk else {
            break;
        };

        let chunk = chunk_res.map_err(|e| {
            let _ = file.flush();
            format!("Stream error (click Download to resume): {e}")
        })?;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;

        let file_pct = if total_bytes > 0 {
            ((downloaded * 100) / total_bytes).min(99)
        } else {
            50
        };
        let overall_pct = (((file_index as u64 * 100) + file_pct) / total_files as u64).min(99) as u8;

        if overall_pct as i16 != last_pct {
            last_pct = overall_pct as i16;
            let _ = app.emit(
                "voca://model-download-progress",
                DownloadProgressPayload {
                    model_id: model_id.to_string(),
                    progress: overall_pct,
                    downloaded_bytes: downloaded,
                    total_bytes,
                },
            );
        }
    }

    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    if let Some(expected_sha) = expected_sha256 {
        if let Err(err) = verify_file_sha256_async(&part_path, expected_sha).await {
            let _ = fs::remove_file(&part_path);
            return Err(err);
        }
    }

    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part_path, dest).map_err(|e| e.to_string())?;

    Ok(downloaded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_registry_json_models() {
        let list = all_models();
        assert_eq!(list.len(), 22);
        assert!(list.iter().all(|m| m.runtime_ready));
        assert!(model_spec("whisper-small").is_some());
        assert!(model_spec("cohere-transcribe-arabic-07-2026").is_some());
    }

    #[test]
    fn sha256_verification_accepts_match_and_rejects_mismatch() {
        let dir = std::env::temp_dir().join(format!("voca-sha-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.bin");
        fs::write(&file, b"voca-audio").unwrap();

        let mut hasher = Sha256::new();
        hasher.update(b"voca-audio");
        let hex = format!("{:x}", hasher.finalize());

        assert!(verify_file_sha256(&file, &hex).is_ok());
        assert!(verify_file_sha256(&file, "deadbeef").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_partial_downloads_on_disk() {
        let dir = std::env::temp_dir().join(format!("voca-part-test-{}", uuid::Uuid::new_v4()));
        let model_dir = dir.join("whisper-small");
        fs::create_dir_all(&model_dir).unwrap();
        let part = part_path_for(&model_dir.join("ggml-small-q8_0.bin"));
        fs::write(&part, b"12345").unwrap();

        assert!(has_partial_download(&dir, "whisper-small"));
        assert!(!is_model_installed(&dir, "whisper-small"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_content_range_headers() {
        assert_eq!(
            parse_content_range(Some("bytes 1024-2047/4096")),
            Some((1024, Some(4096)))
        );
        assert_eq!(
            parse_content_range(Some("bytes 0-511/*")),
            Some((0, None))
        );
        assert_eq!(parse_content_range(Some("items 0-10/20")), None);
        assert_eq!(parse_content_range(None), None);
    }

    #[tokio::test]
    async fn download_cancel_wakes_awaiters() {
        let cancel = Arc::new(DownloadCancel::new());
        let cancel_clone = Arc::clone(&cancel);
        let waiter = tokio::spawn(async move {
            cancel_clone.cancelled().await;
        });
        cancel.cancel();
        assert!(waiter.await.is_ok());
    }
}
