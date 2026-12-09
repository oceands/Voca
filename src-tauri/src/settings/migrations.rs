use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{AppSettings, DictionaryEntry, ModelConfig};

pub fn migrate_legacy_custom_words(settings: &mut AppSettings) {
    if settings.dictionary.is_empty() && !settings.general.custom_words.is_empty() {
        let mut seen_lower: Vec<String> = Vec::new();
        for raw_word in &settings.general.custom_words {
            let trimmed = raw_word.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if seen_lower.contains(&lower) {
                continue;
            }
            seen_lower.push(lower);
            settings.dictionary.push(DictionaryEntry {
                id: format!("dict-word-{}", uuid::Uuid::new_v4()),
                kind: "word".to_string(),
                misspelling: None,
                word: trimmed.to_string(),
                case_sensitive: false,
            });
        }
        settings.general.custom_words.clear();
    }
}

pub fn salvage_settings(raw: &serde_json::Value) -> AppSettings {
    let mut settings = AppSettings::default();
    let Some(obj) = raw.as_object() else {
        return settings;
    };

    if let Some(val) = obj.get("selectedModelId") {
        if let Ok(model_id) = serde_json::from_value::<String>(val.clone()) {
            if !model_id.trim().is_empty() {
                settings.selected_model_id = model_id;
            }
        }
    }
    if let Some(val) = obj.get("selectedLanguages") {
        if let Ok(langs) = serde_json::from_value::<Vec<String>>(val.clone()) {
            if !langs.is_empty() {
                settings.selected_languages = langs;
            }
        }
    }
    if let Some(val) = obj.get("onboardingCompleted").and_then(|v| v.as_bool()) {
        settings.onboarding_completed = val;
    }
    if let Some(val) = obj.get("onboardingStep") {
        if let Ok(step) = serde_json::from_value::<u8>(val.clone()) {
            settings.onboarding_step = step;
        }
    }
    if let Some(val) = obj.get("onboardingVersion") {
        if let Ok(ver) = serde_json::from_value::<u32>(val.clone()) {
            settings.onboarding_version = ver;
        }
    }
    if let Some(val) = obj.get("general") {
        settings.general = salvage_struct(val, settings.general);
    }
    if let Some(val) = obj.get("dictionary") {
        if let Ok(entries) = serde_json::from_value::<Vec<DictionaryEntry>>(val.clone()) {
            settings.dictionary = entries;
        }
    }
    if let Some(val) = obj.get("modelConfigs").and_then(|v| v.as_object()) {
        let mut recovered: HashMap<String, ModelConfig> = HashMap::new();
        for (model_id, cfg_val) in val {
            recovered.insert(
                model_id.clone(),
                salvage_struct(cfg_val, ModelConfig::default()),
            );
        }
        settings.model_configs = recovered;
    }
    if let Some(val) = obj.get("advanced") {
        settings.advanced = salvage_struct(val, settings.advanced);
    }
    if let Some(val) = obj.get("appearance") {
        settings.appearance = salvage_struct(val, settings.appearance);
    }

    settings
}

fn salvage_struct<T>(raw: &serde_json::Value, fallback: T) -> T
where
    T: Serialize + for<'de> Deserialize<'de>,
{
    if let Ok(exact) = serde_json::from_value::<T>(raw.clone()) {
        return exact;
    }
    let Some(raw_obj) = raw.as_object() else {
        return fallback;
    };
    let Ok(mut base_val) = serde_json::to_value(&fallback) else {
        return fallback;
    };
    let Some(base_obj) = base_val.as_object_mut() else {
        return fallback;
    };

    for (key, val) in raw_obj {
        if let Some(existing) = base_obj.get(key).cloned() {
            let candidate = if existing.is_object() && val.is_object() {
                merge_object_fields(&existing, val)
            } else {
                val.clone()
            };
            let mut probe_obj = base_obj.clone();
            probe_obj.insert(key.clone(), candidate.clone());
            if serde_json::from_value::<T>(serde_json::Value::Object(probe_obj)).is_ok() {
                base_obj.insert(key.clone(), candidate);
            } else {
                log::warn!("Ignoring corrupted settings field '{key}'");
            }
        }
    }

    serde_json::from_value(base_val).unwrap_or(fallback)
}

fn merge_object_fields(base: &serde_json::Value, patch: &serde_json::Value) -> serde_json::Value {
    let mut out = base.as_object().cloned().unwrap_or_default();
    if let Some(patch_obj) = patch.as_object() {
        for (k, v) in patch_obj {
            if out
                .get(k)
                .map(|orig| orig.is_boolean() == v.is_boolean())
                .unwrap_or(true)
            {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    serde_json::Value::Object(out)
}
