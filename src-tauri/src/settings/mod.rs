pub mod migrations;

use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError, RwLock};
use std::time::Duration;

fn default_selected_model_id() -> String {
    "whisper-small".to_string()
}

fn default_selected_languages() -> Vec<String> {
    vec!["en".to_string(), "hi".to_string()]
}

fn default_transcribe_shortcut() -> String {
    #[cfg(target_os = "macos")]
    {
        "Cmd+Shift+Space".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Ctrl+Shift+Space".to_string()
    }
}

fn default_shortcut_behavior() -> String {
    "smart".to_string()
}

fn default_cancel_shortcut() -> String {
    "Escape".to_string()
}

fn default_true() -> bool {
    true
}

fn default_compute_device() -> String {
    "auto".to_string()
}

fn default_input_language() -> String {
    "auto".to_string()
}

fn default_chunk_latency_ms() -> i32 {
    240
}

fn default_quantization() -> String {
    "Q4_K_M".to_string()
}

fn default_beam_size() -> i32 {
    2
}

fn default_decoding_strategy() -> String {
    "greedy".to_string()
}

fn default_cpu_threads() -> i32 {
    4
}

fn default_overlay_position() -> String {
    "bottom-center".to_string()
}

fn default_unload_policy() -> String {
    "5m".to_string()
}

fn default_mic_device() -> String {
    "System Default Microphone".to_string()
}

fn default_paste_method() -> String {
    "clipboard-restore".to_string()
}

fn default_vad_threshold() -> f32 {
    0.45
}

fn default_models_directory() -> String {
    #[cfg(target_os = "macos")]
    {
        "~/Library/Application Support/com.voca.desktop/models/".to_string()
    }
    #[cfg(not(target_os = "macos"))]
    {
        "%APPDATA%\\com.voca.desktop\\models\\".to_string()
    }
}

fn default_audio_feedback_volume() -> f32 {
    0.7
}

fn default_theme() -> String {
    "obsidian".to_string()
}

fn default_app_language() -> String {
    "English".to_string()
}

fn default_onboarding_version() -> u32 {
    1
}

fn default_llm_prompt_preset() -> String {
    "clean".to_string()
}

fn default_dictionary_kind() -> String {
    "word".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct DictionaryEntry {
    pub id: String,
    #[serde(default = "default_dictionary_kind")]
    pub kind: String,
    pub misspelling: Option<String>,
    pub word: String,
    pub case_sensitive: bool,
}

impl Default for DictionaryEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: default_dictionary_kind(),
            misspelling: None,
            word: String::new(),
            case_sensitive: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct GeneralSettings {
    #[serde(default = "default_transcribe_shortcut")]
    pub transcribe_shortcut: String,
    #[serde(default = "default_shortcut_behavior")]
    pub shortcut_behavior: String,
    #[serde(default = "default_cancel_shortcut")]
    pub cancel_shortcut: String,
    #[serde(default = "default_true")]
    pub cancel_on_shortcut: bool,
    #[serde(default = "default_true")]
    pub cancel_on_short_tap: bool,
    pub cancel_on_focus_change: bool,
    #[serde(default)]
    pub custom_words: Vec<String>,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            transcribe_shortcut: default_transcribe_shortcut(),
            shortcut_behavior: default_shortcut_behavior(),
            cancel_shortcut: default_cancel_shortcut(),
            cancel_on_shortcut: true,
            cancel_on_short_tap: true,
            cancel_on_focus_change: false,
            custom_words: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelConfig {
    #[serde(default = "default_compute_device")]
    pub compute_device: String,
    #[serde(default = "default_input_language")]
    pub input_language: String,
    pub translate_to_english: bool,
    pub live_preview_enabled: bool,
    #[serde(default = "default_chunk_latency_ms")]
    pub chunk_latency_ms: i32,
    #[serde(default = "default_quantization")]
    pub quantization: String,
    #[serde(default = "default_true")]
    pub smart_punctuation: bool,
    pub style_prompt: String,
    #[serde(default = "default_beam_size")]
    pub beam_size: i32,
    pub temperature: f32,
    pub initial_prompt: String,
    #[serde(default = "default_true")]
    pub vad_filter: bool,
    #[serde(default = "default_decoding_strategy")]
    pub decoding_strategy: String,
    #[serde(default = "default_true")]
    pub itn: bool,
    pub word_timestamps: bool,
    #[serde(default = "default_cpu_threads")]
    pub cpu_threads: i32,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            compute_device: default_compute_device(),
            input_language: default_input_language(),
            translate_to_english: false,
            live_preview_enabled: false,
            chunk_latency_ms: default_chunk_latency_ms(),
            quantization: default_quantization(),
            smart_punctuation: true,
            style_prompt: String::new(),
            beam_size: default_beam_size(),
            temperature: 0.0,
            initial_prompt: String::new(),
            vad_filter: true,
            decoding_strategy: default_decoding_strategy(),
            itn: true,
            word_timestamps: false,
            cpu_threads: default_cpu_threads(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct ExperimentalSettings {
    #[serde(default = "default_true")]
    pub context_aware_formatting: bool,
    #[serde(default = "default_true")]
    pub filler_word_removal: bool,
    pub multi_speaker_diarization: bool,
    pub local_llm_polish: bool,
}

impl Default for ExperimentalSettings {
    fn default() -> Self {
        Self {
            context_aware_formatting: true,
            filler_word_removal: true,
            multi_speaker_diarization: false,
            local_llm_polish: false,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct AdvancedSettings {
    pub start_hidden: bool,
    pub launch_on_startup: bool,
    #[serde(default = "default_true")]
    pub show_tray: bool,
    #[serde(default = "default_overlay_position")]
    pub overlay_position: String,
    #[serde(default = "default_unload_policy")]
    pub unload_model_policy: String,
    #[serde(default = "default_mic_device")]
    pub mic_device: String,
    #[serde(default = "default_paste_method")]
    pub paste_method: String,
    #[serde(default = "default_vad_threshold")]
    pub vad_threshold: f32,
    #[serde(default = "default_models_directory")]
    pub models_directory: String,
    #[serde(default = "default_true")]
    pub audio_feedback_enabled: bool,
    #[serde(default = "default_audio_feedback_volume")]
    pub audio_feedback_volume: f32,
    pub mute_while_recording: bool,
    pub llm_polish_enabled: bool,
    pub llm_endpoint: Option<String>,
    pub llm_model: Option<String>,
    pub llm_api_key: Option<String>,
    #[serde(default = "default_llm_prompt_preset")]
    pub llm_prompt_preset: String,
    #[serde(default)]
    pub llm_custom_prompt: String,
    pub experimental: ExperimentalSettings,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            start_hidden: false,
            launch_on_startup: false,
            show_tray: true,
            overlay_position: default_overlay_position(),
            unload_model_policy: default_unload_policy(),
            mic_device: default_mic_device(),
            paste_method: default_paste_method(),
            vad_threshold: default_vad_threshold(),
            models_directory: default_models_directory(),
            audio_feedback_enabled: true,
            audio_feedback_volume: default_audio_feedback_volume(),
            mute_while_recording: false,
            llm_polish_enabled: false,
            llm_endpoint: None,
            llm_model: None,
            llm_api_key: None,
            llm_prompt_preset: default_llm_prompt_preset(),
            llm_custom_prompt: String::new(),
            experimental: ExperimentalSettings::default(),
        }
    }
}

impl fmt::Debug for AdvancedSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdvancedSettings")
            .field("start_hidden", &self.start_hidden)
            .field("launch_on_startup", &self.launch_on_startup)
            .field("show_tray", &self.show_tray)
            .field("overlay_position", &self.overlay_position)
            .field("unload_model_policy", &self.unload_model_policy)
            .field("mic_device", &self.mic_device)
            .field("paste_method", &self.paste_method)
            .field("vad_threshold", &self.vad_threshold)
            .field("models_directory", &self.models_directory)
            .field("audio_feedback_enabled", &self.audio_feedback_enabled)
            .field("audio_feedback_volume", &self.audio_feedback_volume)
            .field("mute_while_recording", &self.mute_while_recording)
            .field("llm_polish_enabled", &self.llm_polish_enabled)
            .field("llm_endpoint", &self.llm_endpoint)
            .field("llm_model", &self.llm_model)
            .field(
                "llm_api_key",
                &self.llm_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .field("llm_prompt_preset", &self.llm_prompt_preset)
            .field("llm_custom_prompt", &self.llm_custom_prompt)
            .field("experimental", &self.experimental)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct AppearanceSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_app_language")]
    pub app_language: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            app_language: default_app_language(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_selected_model_id")]
    pub selected_model_id: String,
    #[serde(default = "default_selected_languages")]
    pub selected_languages: Vec<String>,
    pub onboarding_completed: bool,
    pub onboarding_step: u8,
    #[serde(default = "default_onboarding_version")]
    pub onboarding_version: u32,
    pub general: GeneralSettings,
    #[serde(default)]
    pub dictionary: Vec<DictionaryEntry>,
    pub model_configs: HashMap<String, ModelConfig>,
    pub advanced: AdvancedSettings,
    pub appearance: AppearanceSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            selected_model_id: default_selected_model_id(),
            selected_languages: default_selected_languages(),
            onboarding_completed: false,
            onboarding_step: 0,
            onboarding_version: default_onboarding_version(),
            general: GeneralSettings::default(),
            dictionary: Vec::new(),
            model_configs: HashMap::new(),
            advanced: AdvancedSettings::default(),
            appearance: AppearanceSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn load_from_path_with_status(path: &Path) -> (Option<Self>, bool) {
        let Ok(raw) = fs::read_to_string(path) else {
            return (None, false);
        };
        let raw_val_opt = serde_json::from_str::<serde_json::Value>(&raw).ok();
        let has_onboarding_flag = raw_val_opt
            .as_ref()
            .and_then(|v| v.as_object())
            .map(|obj| obj.contains_key("onboardingCompleted"))
            .unwrap_or(false);

        let mut salvaged = false;
        let mut settings = match serde_json::from_str::<AppSettings>(&raw) {
            Ok(parsed) => parsed,
            Err(err) => {
                log::warn!("Settings JSON full parse failed ({err}); salvaging valid fields");
                salvaged = true;
                match raw_val_opt {
                    Some(ref raw_val) => migrations::salvage_settings(raw_val),
                    None => AppSettings::default(),
                }
            }
        };
        if !has_onboarding_flag {
            // Existing installs predating onboarding should open straight into the app.
            settings.onboarding_completed = true;
        }
        migrations::migrate_legacy_custom_words(&mut settings);
        (Some(settings), salvaged)
    }

    pub fn load_from_path(path: &Path) -> Option<Self> {
        Self::load_from_path_with_status(path).0
    }

    pub fn migrate_legacy_custom_words(&mut self) {
        migrations::migrate_legacy_custom_words(self);
    }

    pub fn dictionary_target_words(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen_lower = Vec::new();
        let source: Box<dyn Iterator<Item = &str>> = if !self.dictionary.is_empty() {
            Box::new(self.dictionary.iter().map(|e| e.word.as_str()))
        } else {
            Box::new(self.general.custom_words.iter().map(|s| s.as_str()))
        };

        for raw in source {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if !seen_lower.contains(&lower) {
                seen_lower.push(lower);
                out.push(trimmed.to_string());
            }
        }
        out
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let serialized = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp_path = path.with_extension("json.tmp");
        fs::write(&tmp_path, serialized).map_err(|e| e.to_string())?;
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp_path, path).map_err(|e| e.to_string())
    }

    pub fn active_model_config(&self) -> ModelConfig {
        self.model_configs
            .get(&self.selected_model_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn unload_timeout(&self) -> Option<Duration> {
        match self.advanced.unload_model_policy.as_str() {
            "2m" => Some(Duration::from_secs(120)),
            "5m" => Some(Duration::from_secs(300)),
            "15m" => Some(Duration::from_secs(900)),
            _ => None,
        }
    }
}

pub struct SettingsManager {
    data_dir: PathBuf,
    io_lock: Mutex<()>,
    current: RwLock<AppSettings>,
}

impl SettingsManager {
    pub fn new(data_dir: PathBuf) -> (Self, bool) {
        let _ = fs::create_dir_all(&data_dir);
        let settings_path = data_dir.join("settings.json");
        let (loaded, salvaged) = AppSettings::load_from_path_with_status(&settings_path);
        let initial = loaded.unwrap_or_default();
        let manager = Self {
            data_dir,
            io_lock: Mutex::new(()),
            current: RwLock::new(initial),
        };
        let _ = manager.ensure_dirs();
        (manager, salvaged)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    pub fn models_dir(&self) -> PathBuf {
        self.data_dir.join("models")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("voca.db")
    }

    pub fn recordings_dir(&self) -> PathBuf {
        self.data_dir.join("recordings")
    }

    pub fn ensure_dirs(&self) -> Result<(), String> {
        fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.models_dir()).map_err(|e| e.to_string())?;
        fs::create_dir_all(self.recordings_dir()).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn snapshot(&self) -> AppSettings {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn load_from_disk(&self) -> Result<Option<AppSettings>, String> {
        let _guard = self.io_lock.lock().unwrap_or_else(PoisonError::into_inner);
        self.ensure_dirs()?;
        let path = self.settings_path();
        if !path.is_file() {
            return Ok(None);
        }
        let loaded = AppSettings::load_from_path(&path);
        if let Some(ref cfg) = loaded {
            let mut guard = self.current.write().unwrap_or_else(PoisonError::into_inner);
            *guard = cfg.clone();
        }
        Ok(loaded)
    }

    pub fn save(&self, mut next: AppSettings) -> Result<(AppSettings, AppSettings), String> {
        let prev = self.snapshot();
        next.migrate_legacy_custom_words();
        if !next.dictionary.is_empty() {
            next.general.custom_words.clear();
        }

        {
            let _guard = self.io_lock.lock().unwrap_or_else(PoisonError::into_inner);
            self.ensure_dirs()?;
            next.save_to_path(&self.settings_path())?;
        }

        {
            let mut guard = self.current.write().unwrap_or_else(PoisonError::into_inner);
            *guard = next.clone();
        }

        Ok((prev, next))
    }

    pub fn update_dictionary(&self, entries: Vec<DictionaryEntry>) -> Result<AppSettings, String> {
        let mut next = self.snapshot();
        next.dictionary = entries;
        if !next.dictionary.is_empty() {
            next.general.custom_words.clear();
        }
        let (_, saved) = self.save(next)?;
        Ok(saved)
    }

    pub fn update_model_config(
        &self,
        model_id: String,
        config: ModelConfig,
    ) -> Result<AppSettings, String> {
        let mut next = self.snapshot();
        next.model_configs.insert(model_id, config);
        let (_, saved) = self.save(next)?;
        Ok(saved)
    }

    pub fn set_selected_model(
        &self,
        model_id: String,
    ) -> Result<(AppSettings, AppSettings), String> {
        let mut next = self.snapshot();
        next.selected_model_id = model_id;
        self.save(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_round_trip_camel_case() {
        let cfg = AppSettings::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("\"selectedModelId\""));
        assert!(json.contains("\"shortcutBehavior\""));
        let decoded: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, decoded);
    }

    #[test]
    fn partial_salvage_preserves_valid_fields() {
        let dir = std::env::temp_dir().join(format!("voca-settings-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");

        let broken_json = r#"{
            "selectedModelId": "whisper-large-v3",
            "selectedLanguages": ["en", "de"],
            "general": {
                "transcribeShortcut": "Alt+Space",
                "cancelOnShortTap": "corrupted-string"
            },
            "advanced": {
                "startHidden": true,
                "vadThreshold": "not-a-number"
            }
        }"#;
        fs::write(&path, broken_json).unwrap();

        let (loaded_opt, salvaged) = AppSettings::load_from_path_with_status(&path);
        let loaded = loaded_opt.unwrap();
        assert!(salvaged);
        assert_eq!(loaded.selected_model_id, "whisper-large-v3");
        assert_eq!(loaded.selected_languages, vec!["en", "de"]);
        assert_eq!(loaded.general.transcribe_shortcut, "Alt+Space");
        assert!(loaded.general.cancel_on_short_tap);
        assert!(loaded.advanced.start_hidden);
        assert!((loaded.advanced.vad_threshold - 0.45).abs() < 1e-6);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn debug_redacts_api_key() {
        let mut adv = AdvancedSettings::default();
        adv.llm_api_key = Some("sk-secret-token-12345".to_string());
        let rendered = format!("{adv:?}");
        assert!(rendered.contains("[REDACTED]"));
        assert!(!rendered.contains("sk-secret-token-12345"));
    }

    #[test]
    fn migrates_legacy_custom_words_into_dictionary() {
        let dir =
            std::env::temp_dir().join(format!("voca-dict-migrate-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");

        let legacy_json = r#"{
            "selectedModelId": "whisper-small",
            "general": {
                "customWords": ["Voca", "voca", "  Silero VAD  ", ""]
            }
        }"#;
        fs::write(&path, legacy_json).unwrap();

        let loaded = AppSettings::load_from_path(&path).unwrap();
        assert_eq!(loaded.dictionary.len(), 2);
        assert_eq!(loaded.dictionary[0].kind, "word");
        assert_eq!(loaded.dictionary[0].word, "Voca");
        assert_eq!(loaded.dictionary[1].word, "Silero VAD");
        assert!(loaded.general.custom_words.is_empty());

        loaded.save_to_path(&path).unwrap();
        let saved_raw = fs::read_to_string(&path).unwrap();
        let saved_val: serde_json::Value = serde_json::from_str(&saved_raw).unwrap();
        assert_eq!(saved_val["dictionary"].as_array().unwrap().len(), 2);
        assert!(saved_val["general"]["customWords"]
            .as_array()
            .unwrap()
            .is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn granular_updates_persist_atomically() {
        let dir = std::env::temp_dir().join(format!("voca-settings-mgr-{}", uuid::Uuid::new_v4()));
        let (mgr, salvaged) = SettingsManager::new(dir.clone());
        assert!(!salvaged);

        let updated = mgr
            .update_dictionary(vec![DictionaryEntry {
                id: "1".to_string(),
                kind: "word".to_string(),
                misspelling: None,
                word: "Antigravity".to_string(),
                case_sensitive: true,
            }])
            .unwrap();
        assert_eq!(updated.dictionary.len(), 1);
        assert_eq!(mgr.snapshot().dictionary[0].word, "Antigravity");

        let mut cfg = ModelConfig::default();
        cfg.beam_size = 5;
        let updated2 = mgr
            .update_model_config("whisper-small".to_string(), cfg)
            .unwrap();
        assert_eq!(updated2.model_configs["whisper-small"].beam_size, 5);

        let (prev, next) = mgr
            .set_selected_model("cohere-transcribe-arabic-07-2026".to_string())
            .unwrap();
        assert_eq!(prev.selected_model_id, "whisper-small");
        assert_eq!(next.selected_model_id, "cohere-transcribe-arabic-07-2026");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn onboarding_defaults_and_legacy_migration() {
        let fresh = AppSettings::default();
        assert!(!fresh.onboarding_completed);
        assert_eq!(fresh.onboarding_step, 0);
        assert_eq!(fresh.onboarding_version, 1);

        let dir =
            std::env::temp_dir().join(format!("voca-onb-migrate-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let legacy_path = dir.join("legacy.json");
        fs::write(&legacy_path, r#"{"selectedModelId":"whisper-small"}"#).unwrap();
        let legacy = AppSettings::load_from_path(&legacy_path).unwrap();
        assert!(legacy.onboarding_completed);

        let in_progress_path = dir.join("progress.json");
        fs::write(
            &in_progress_path,
            r#"{"onboardingCompleted":false,"onboardingStep":3,"onboardingVersion":1}"#,
        )
        .unwrap();
        let in_progress = AppSettings::load_from_path(&in_progress_path).unwrap();
        assert!(!in_progress.onboarding_completed);
        assert_eq!(in_progress.onboarding_step, 3);
        assert_eq!(in_progress.onboarding_version, 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
