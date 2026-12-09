pub mod cleanup;
pub mod polish;

use crate::settings::{AppSettings, DictionaryEntry};

pub fn post_process_text(raw: &str, settings: &AppSettings, language: &str) -> String {
    if !settings.dictionary.is_empty() || settings.general.custom_words.is_empty() {
        return cleanup::clean_transcript(
            raw,
            settings.advanced.experimental.filler_word_removal,
            &settings.dictionary,
            language,
        );
    }

    let legacy_entries: Vec<DictionaryEntry> = settings
        .general
        .custom_words
        .iter()
        .filter_map(|w| {
            let trimmed = w.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(DictionaryEntry {
                    id: trimmed.to_string(),
                    kind: "word".to_string(),
                    misspelling: None,
                    word: trimmed.to_string(),
                    case_sensitive: false,
                })
            }
        })
        .collect();

    cleanup::clean_transcript(
        raw,
        settings.advanced.experimental.filler_word_removal,
        &legacy_entries,
        language,
    )
}
