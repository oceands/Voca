use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const CATALOG_JSON: &str = include_str!("catalog.json");

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFile {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelBenchmarks {
    pub accuracy: u32,
    pub speed: u32,
    pub multilingual: u32,
    pub efficiency: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelCapabilities {
    pub streaming: bool,
    pub translate: bool,
    pub language_detection: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelDefaultParams {
    pub compute_device: String,
    #[serde(default)]
    pub quantization: Option<String>,
    #[serde(default)]
    pub beam_size: Option<i32>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub chunk_latency_ms: Option<i32>,
    #[serde(default)]
    pub cpu_threads: Option<i32>,
    #[serde(default)]
    pub decoding_strategy: Option<String>,
    #[serde(default)]
    pub itn: Option<bool>,
    #[serde(default)]
    pub word_timestamps: Option<bool>,
    #[serde(default)]
    pub smart_punctuation: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    pub description: String,
    pub repo: String,
    pub engine: String,
    pub license: String,
    pub runtime_ready: bool,
    pub speed: u32,
    pub size_label: String,
    pub size_mb: u32,
    pub supported_languages: Vec<String>,
    pub scores: HashMap<String, u32>,
    pub benchmarks: ModelBenchmarks,
    pub capabilities: ModelCapabilities,
    pub default_params: ModelDefaultParams,
    pub files: Vec<CatalogFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VadCatalogEntry {
    pub id: String,
    pub file_name: String,
    pub sha256: String,
    pub license: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CatalogRoot {
    pub schema_version: u32,
    pub vad: VadCatalogEntry,
    pub models: Vec<CatalogModel>,
}

/// Canonicalize spoken language tags into Voca's unified ISO code set.
/// Preserves `zh-TW` separately from `zh`, strips regional subtags otherwise,
/// and maps legacy ISO aliases (`no -> nb`, `tl -> fil`, `jw -> jv`, `iw -> he`).
pub fn canonicalize_language_code(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase().replace('_', "-");
    if lower == "zh-tw"
        || lower == "zh-hant"
        || lower.starts_with("zh-tw-")
        || lower.starts_with("zh-hant-")
    {
        return "zh-TW".to_string();
    }
    let base = lower.split('-').next().unwrap_or(lower.as_str());
    match base {
        "no" => "nb".to_string(),
        "tl" => "fil".to_string(),
        "jw" => "jv".to_string(),
        "iw" => "he".to_string(),
        other => other.to_string(),
    }
}

impl CatalogRoot {
    #[allow(dead_code)]
    pub fn all_supported_languages(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for model in &self.models {
            for raw in &model.supported_languages {
                let code = canonicalize_language_code(raw);
                if !code.is_empty() && seen.insert(code.clone()) {
                    out.push(code);
                }
            }
        }
        out.sort();
        out
    }
}

static CATALOG: OnceLock<CatalogRoot> = OnceLock::new();

pub fn catalog() -> &'static CatalogRoot {
    CATALOG.get_or_init(|| {
        let root: CatalogRoot =
            serde_json::from_str(CATALOG_JSON).expect("catalog.json must be valid JSON");
        assert_eq!(
            root.schema_version, 1,
            "Unsupported catalog.json schemaVersion"
        );
        root
    })
}

pub fn all_models() -> &'static [CatalogModel] {
    &catalog().models
}

pub fn model_by_id(model_id: &str) -> Option<&'static CatalogModel> {
    catalog().models.iter().find(|m| m.id == model_id)
}

pub fn vad_spec() -> &'static VadCatalogEntry {
    &catalog().vad
}

pub fn vad_model_path(models_dir: &Path) -> PathBuf {
    models_dir.join("vad").join(&vad_spec().file_name)
}

#[allow(dead_code)]
pub fn model_supports_language(model_id: &str, lang: &str) -> bool {
    let target = canonicalize_language_code(lang);
    if target.is_empty() || target == "auto" {
        return true;
    }
    model_by_id(model_id)
        .map(|m| {
            m.supported_languages
                .iter()
                .any(|supported| canonicalize_language_code(supported) == target)
        })
        .unwrap_or(false)
}

pub fn resolve_model_entry_path(models_dir: &Path, model_id: &str) -> Option<PathBuf> {
    let dir = models_dir.join(model_id);
    if let Some(entry) = model_by_id(model_id) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_schema_and_count_valid() {
        let root = catalog();
        assert_eq!(root.schema_version, 1);
        assert_eq!(root.models.len(), 25);
        assert_eq!(root.vad.id, "silero-vad");
        assert!(root.models.iter().all(|m| m.runtime_ready));
        assert!(
            root.all_supported_languages().len() >= 100,
            "Expected at least 100 spoken languages, found {}",
            root.all_supported_languages().len()
        );
    }

    #[test]
    fn catalog_ids_unique_and_sha256_valid() {
        let mut seen = HashSet::new();
        for model in all_models() {
            assert!(
                seen.insert(model.id.as_str()),
                "Duplicate model id: {}",
                model.id
            );
            assert!(!model.files.is_empty(), "Model {} has no files", model.id);
            for f in &model.files {
                assert!(
                    f.url.starts_with("https://huggingface.co/"),
                    "Unexpected URL for {}: {}",
                    model.id,
                    f.url
                );
                let sha = f.sha256.as_deref().unwrap_or("");
                assert_eq!(sha.len(), 64, "Invalid SHA-256 length for {}", model.id);
                assert!(
                    sha.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')),
                    "Non-hex SHA-256 for {}",
                    model.id
                );
            }
        }
    }

    #[test]
    fn cohere_arabic_present_and_capabilities_correct() {
        let arabic = model_by_id("cohere-transcribe-arabic-07-2026")
            .expect("cohere-transcribe-arabic-07-2026 must exist");
        assert_eq!(arabic.supported_languages, vec!["ar", "en"]);
        assert!(!arabic.capabilities.language_detection);
        assert!(!arabic.capabilities.streaming);
        assert!(!arabic.capabilities.translate);
        assert!(model_supports_language(
            "cohere-transcribe-arabic-07-2026",
            "ar"
        ));
        assert!(model_supports_language(
            "cohere-transcribe-arabic-07-2026",
            "en"
        ));
        assert!(!model_supports_language(
            "cohere-transcribe-arabic-07-2026",
            "fr"
        ));

        let cohere2 =
            model_by_id("cohere-transcribe-2.0").expect("cohere-transcribe-2.0 must exist");
        assert!(cohere2.capabilities.language_detection);
        assert!(model_supports_language("cohere-transcribe-2.0", "ar"));
        assert!(model_supports_language("cohere-transcribe-2.0", "en"));
    }

    #[test]
    fn voxtral_realtime_supports_arabic_and_streaming() {
        let voxtral =
            model_by_id("voxtral-mini-4b-realtime").expect("voxtral-mini-4b-realtime must exist");
        assert!(voxtral.capabilities.streaming);
        assert!(!voxtral.capabilities.translate);
        assert!(voxtral.capabilities.language_detection);
        assert!(model_supports_language("voxtral-mini-4b-realtime", "ar"));
    }

    #[test]
    fn canonicalizes_language_aliases_and_supports_new_streaming_models() {
        assert_eq!(canonicalize_language_code("en-US"), "en");
        assert_eq!(canonicalize_language_code("ar_EG"), "ar");
        assert_eq!(canonicalize_language_code("zh-TW"), "zh-TW");
        assert_eq!(canonicalize_language_code("zh_Hant"), "zh-TW");
        assert_eq!(canonicalize_language_code("no"), "nb");
        assert_eq!(canonicalize_language_code("nb-NO"), "nb");
        assert_eq!(canonicalize_language_code("tl"), "fil");
        assert_eq!(canonicalize_language_code("fil-PH"), "fil");
        assert_eq!(canonicalize_language_code("jw"), "jv");
        assert_eq!(canonicalize_language_code("iw"), "he");

        assert!(model_supports_language("whisper-large-v3-turbo", "ur"));
        assert!(model_supports_language("whisper-large-v3-turbo", "no"));
        assert!(model_supports_language("whisper-large-v3-turbo", "tl"));
        assert!(model_supports_language("whisper-large-v3-turbo", "yue"));

        let nemotron = model_by_id("nemotron-3.5-asr-streaming-0.6b")
            .expect("nemotron-3.5-asr-streaming-0.6b must exist");
        assert!(nemotron.capabilities.streaming);
        assert!(nemotron.capabilities.language_detection);

        let parakeet_unified =
            model_by_id("parakeet-unified-en-0.6b").expect("parakeet-unified-en-0.6b must exist");
        assert!(parakeet_unified.capabilities.streaming);
        assert!(!parakeet_unified.capabilities.language_detection);
        assert_eq!(parakeet_unified.supported_languages, vec!["en"]);
    }
}
