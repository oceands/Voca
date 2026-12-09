use crate::settings::DictionaryEntry;
use regex::Regex;
use std::sync::OnceLock;
use strsim::normalized_levenshtein;

fn universal_filler_pattern() -> &'static str {
    r"(?:uh+|uhh+|umm+|erm+|hm+|mhm+)"
}

fn english_and_universal_filler_pattern() -> &'static str {
    r"(?:uh+|uhh+|umm+|erm+|hm+|mhm+|um+|ah+|eh+)"
}

fn opener_regex(include_english: bool) -> &'static Regex {
    if include_english {
        static EN_RE: OnceLock<Regex> = OnceLock::new();
        EN_RE.get_or_init(|| {
            let pat = format!(
                r"(?i)(^|[.!?]\s+)(?:{}\b[,\s]*)+([[:alpha:]])",
                english_and_universal_filler_pattern()
            );
            Regex::new(&pat).expect("valid opener filler regex")
        })
    } else {
        static UNIV_RE: OnceLock<Regex> = OnceLock::new();
        UNIV_RE.get_or_init(|| {
            let pat = format!(
                r"(?i)(^|[.!?]\s+)(?:{}\b[,\s]*)+([[:alpha:]])",
                universal_filler_pattern()
            );
            Regex::new(&pat).expect("valid universal opener regex")
        })
    }
}

fn filler_regex(include_english: bool) -> &'static Regex {
    if include_english {
        static EN_RE: OnceLock<Regex> = OnceLock::new();
        EN_RE.get_or_init(|| {
            let pat = format!(
                r"(?i)(^|[.!?\s,])\b{}\b[,]?",
                english_and_universal_filler_pattern()
            );
            Regex::new(&pat).expect("valid filler regex")
        })
    } else {
        static UNIV_RE: OnceLock<Regex> = OnceLock::new();
        UNIV_RE.get_or_init(|| {
            let pat = format!(r"(?i)(^|[.!?\s,])\b{}\b[,]?", universal_filler_pattern());
            Regex::new(&pat).expect("valid universal filler regex")
        })
    }
}

fn extra_space_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[ \t]{2,}").expect("valid space regex"))
}

fn space_before_punct_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s+([,.;:!?])").expect("valid punct regex"))
}

pub fn clean_transcript(
    text: &str,
    filler_removal: bool,
    dictionary: &[DictionaryEntry],
    language: &str,
) -> String {
    let mut out = text.trim().to_string();
    if out.is_empty() {
        return out;
    }

    if filler_removal {
        let lang_norm = language.trim().to_lowercase();
        let include_english = lang_norm.is_empty()
            || lang_norm == "auto"
            || lang_norm == "en"
            || lang_norm.starts_with("en-");
        out = strip_fillers(&out, include_english);
        out = collapse_stutters(&out);
    }

    out = normalize_punctuation_spacing(&out);

    let mut tokens: Vec<DictToken> = out
        .split_whitespace()
        .map(|t| DictToken {
            text: t.to_string(),
            locked: false,
        })
        .collect();

    if !tokens.is_empty() && !dictionary.is_empty() {
        apply_exact_replacements(&mut tokens, dictionary);

        let mut unique_words: Vec<String> = Vec::new();
        let mut seen_lower: Vec<String> = Vec::new();
        for entry in dictionary {
            let trimmed = entry.word.trim();
            if trimmed.is_empty() {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if !seen_lower.contains(&lower) {
                seen_lower.push(lower);
                unique_words.push(trimmed.to_string());
            }
        }
        if !unique_words.is_empty() {
            apply_custom_vocabulary(&mut tokens, &unique_words);
        }

        out = tokens
            .into_iter()
            .map(|t| t.text)
            .collect::<Vec<_>>()
            .join(" ");
    }

    normalize_punctuation_spacing(&out).trim().to_string()
}

fn strip_fillers(input: &str, include_english: bool) -> String {
    // Only capitalize the following word at positions where a sentence-opening filler was removed
    let after_openers =
        opener_regex(include_english).replace_all(input, |caps: &regex::Captures| {
            let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let next_ch = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            format!("{prefix}{}", next_ch.to_uppercase())
        });

    let stripped = filler_regex(include_english).replace_all(&after_openers, "$1");
    let collapsed = extra_space_regex().replace_all(&stripped, " ");
    collapsed
        .trim_start_matches(|c: char| c == ',' || c.is_whitespace())
        .to_string()
}

fn collapse_stutters(input: &str) -> String {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.len() < 3 {
        return input.to_string();
    }

    let mut result: Vec<&str> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        let base_norm = tokens[i]
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if base_norm.is_empty() {
            result.push(tokens[i]);
            i += 1;
            continue;
        }

        let mut j = i + 1;
        while j < tokens.len() {
            let next_norm = tokens[j]
                .trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase();
            if next_norm == base_norm {
                j += 1;
            } else {
                break;
            }
        }

        let run_len = j - i;
        if run_len >= 3 {
            result.push(tokens[j - 1]);
            i = j;
        } else {
            result.push(tokens[i]);
            i += 1;
        }
    }

    result.join(" ")
}

fn normalize_punctuation_spacing(input: &str) -> String {
    let s1 = space_before_punct_regex().replace_all(input, "$1");
    let s2 = extra_space_regex().replace_all(&s1, " ");
    s2.trim().to_string()
}

#[derive(Debug, Clone)]
struct DictToken {
    text: String,
    locked: bool,
}

fn split_edge_punct(token: &str) -> (&str, &str, &str) {
    let start_byte = token
        .char_indices()
        .find(|&(_, c)| c.is_alphanumeric())
        .map(|(i, _)| i)
        .unwrap_or(token.len());
    let end_byte = token
        .char_indices()
        .rev()
        .find(|&(_, c)| c.is_alphanumeric())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(start_byte);
    if start_byte >= end_byte {
        return (token, "", "");
    }
    (
        &token[..start_byte],
        &token[start_byte..end_byte],
        &token[end_byte..],
    )
}

fn apply_exact_replacements(tokens: &mut Vec<DictToken>, dictionary: &[DictionaryEntry]) {
    struct Rule<'a> {
        misspelling_words: Vec<&'a str>,
        misspelling_joined: String,
        target: &'a str,
        case_sensitive: bool,
    }

    let mut rules: Vec<Rule<'_>> = dictionary
        .iter()
        .filter(|e| e.kind == "replacement")
        .filter_map(|e| {
            let mis = e.misspelling.as_deref()?.trim();
            let target = e.word.trim();
            if mis.is_empty() || target.is_empty() {
                return None;
            }
            let mis_words: Vec<&str> = mis.split_whitespace().collect();
            if mis_words.is_empty() {
                return None;
            }
            Some(Rule {
                misspelling_joined: mis_words.join(" "),
                misspelling_words: mis_words,
                target,
                case_sensitive: e.case_sensitive,
            })
        })
        .collect();

    if rules.is_empty() {
        return;
    }

    // Sort longest misspelling first (word count descending, then character length descending)
    rules.sort_by(|a, b| {
        b.misspelling_words
            .len()
            .cmp(&a.misspelling_words.len())
            .then_with(|| {
                b.misspelling_joined
                    .chars()
                    .count()
                    .cmp(&a.misspelling_joined.chars().count())
            })
    });

    for rule in rules {
        let span = rule.misspelling_words.len();
        let target_cmp = if rule.case_sensitive {
            rule.misspelling_joined.clone()
        } else {
            rule.misspelling_joined.to_lowercase()
        };

        let mut i = 0;
        while i + span <= tokens.len() {
            if tokens[i..i + span].iter().any(|t| t.locked) {
                i += 1;
                continue;
            }

            let matched_replacement: Option<(String, String, String)> = {
                let parsed: Vec<(&str, &str, &str)> = tokens[i..i + span]
                    .iter()
                    .map(|t| split_edge_punct(&t.text))
                    .collect();

                let boundary_broken = if span > 1 {
                    parsed[..span - 1].iter().any(|p| !p.2.is_empty())
                        || parsed[1..].iter().any(|p| !p.0.is_empty())
                } else {
                    false
                };

                if boundary_broken || parsed.iter().any(|p| p.1.is_empty()) {
                    None
                } else {
                    let candidate = parsed.iter().map(|p| p.1).collect::<Vec<_>>().join(" ");
                    let matches = if rule.case_sensitive {
                        candidate == target_cmp
                    } else {
                        candidate.to_lowercase() == target_cmp
                    };
                    if matches {
                        let lead = parsed[0].0.to_string();
                        let trail = parsed[span - 1].2.to_string();
                        let rep = preserve_sentence_cap_if_needed(&candidate, rule.target);
                        Some((lead, rep, trail))
                    } else {
                        None
                    }
                }
            };

            if let Some((lead, rep, trail)) = matched_replacement {
                let rep_words: Vec<&str> = rep.split_whitespace().collect();
                let mut new_tokens = Vec::with_capacity(rep_words.len().max(1));
                if rep_words.len() <= 1 {
                    new_tokens.push(DictToken {
                        text: format!("{lead}{rep}{trail}"),
                        locked: true,
                    });
                } else {
                    for (idx, w) in rep_words.iter().enumerate() {
                        let text = if idx == 0 {
                            format!("{lead}{w}")
                        } else if idx == rep_words.len() - 1 {
                            format!("{w}{trail}")
                        } else {
                            (*w).to_string()
                        };
                        new_tokens.push(DictToken { text, locked: true });
                    }
                }
                let advance = new_tokens.len();
                tokens.splice(i..i + span, new_tokens);
                i += advance;
            } else {
                i += 1;
            }
        }
    }
}

fn apply_custom_vocabulary(tokens: &mut Vec<DictToken>, custom_words: &[String]) {
    if tokens.is_empty() {
        return;
    }

    let mut out: Vec<DictToken> = Vec::with_capacity(tokens.len());
    let mut i = 0;

    while i < tokens.len() {
        let mut matched: Option<(usize, Vec<DictToken>)> = None;

        for span in [3usize, 2, 1] {
            if i + span > tokens.len() {
                continue;
            }
            if tokens[i..i + span].iter().any(|t| t.locked) {
                continue;
            }
            let parsed: Vec<(&str, &str, &str)> = tokens[i..i + span]
                .iter()
                .map(|t| split_edge_punct(&t.text))
                .collect();
            if span > 1 {
                let crosses_trailing = parsed[..span - 1].iter().any(|p| !p.2.is_empty());
                let crosses_leading = parsed[1..].iter().any(|p| !p.0.is_empty());
                if crosses_trailing || crosses_leading {
                    continue;
                }
            }

            let core_parts: Vec<&str> = parsed.iter().map(|p| p.1).collect();
            if core_parts.iter().any(|p| p.is_empty()) {
                continue;
            }
            let candidate = core_parts.join(" ");
            let cand_lower = candidate.to_lowercase();

            let mut best_target: Option<&str> = None;
            let mut best_score = 0.0_f64;

            for target in custom_words {
                let target_lower = target.to_lowercase();
                if cand_lower == target_lower {
                    best_target = Some(target.as_str());
                    break;
                }
                let target_word_count = target.split_whitespace().count();
                if target_word_count != span {
                    continue;
                }
                if target_lower.chars().count() <= 2 {
                    continue;
                }
                let score = normalized_levenshtein(&cand_lower, &target_lower);
                let min_thresh = if span > 1 { 0.74 } else { 0.78 };
                if score >= min_thresh && score > best_score {
                    best_score = score;
                    best_target = Some(target.as_str());
                }
            }

            if let Some(target) = best_target {
                let lead = parsed[0].0;
                let trail = parsed[span - 1].2;
                let replacement = preserve_sentence_cap_if_needed(&candidate, target);
                matched = Some((
                    span,
                    vec![DictToken {
                        text: format!("{lead}{replacement}{trail}"),
                        locked: true,
                    }],
                ));
                break;
            }
        }

        if let Some((span, mut rep)) = matched {
            out.append(&mut rep);
            i += span;
        } else {
            out.push(tokens[i].clone());
            i += 1;
        }
    }

    *tokens = out;
}

fn preserve_sentence_cap_if_needed(original: &str, target: &str) -> String {
    let orig_starts_upper = original
        .chars()
        .next()
        .map(|c| c.is_uppercase())
        .unwrap_or(false);
    let target_has_upper = target.chars().any(|c| c.is_uppercase());

    if orig_starts_upper && !target_has_upper {
        let mut chars = target.chars();
        if let Some(first) = chars.next() {
            return format!("{}{}", first.to_uppercase(), chars.as_str());
        }
    }
    target.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_entry(word: &str) -> DictionaryEntry {
        DictionaryEntry {
            id: word.to_string(),
            kind: "word".to_string(),
            misspelling: None,
            word: word.to_string(),
            case_sensitive: false,
        }
    }

    fn repl_entry(misspelling: &str, word: &str, case_sensitive: bool) -> DictionaryEntry {
        DictionaryEntry {
            id: format!("{misspelling}->{word}"),
            kind: "replacement".to_string(),
            misspelling: Some(misspelling.to_string()),
            word: word.to_string(),
            case_sensitive,
        }
    }

    #[test]
    fn removes_fillers_without_mangling_dotted_identifiers() {
        let cleaned = clean_transcript(
            "Um, check settings.json and v0.1.0 today. Erm, it works!",
            true,
            &[],
            "en",
        );
        assert_eq!(cleaned, "Check settings.json and v0.1.0 today. It works!");
    }

    #[test]
    fn gates_english_fillers_from_other_languages() {
        let de = clean_transcript("Wir treffen uns um acht Uhr, ah ja.", true, &[], "de");
        assert_eq!(de, "Wir treffen uns um acht Uhr, ah ja.");

        let en = clean_transcript("We meet, um, at eight, ah yes.", true, &[], "en");
        assert_eq!(en, "We meet, at eight, yes.");
    }

    #[test]
    fn collapses_stutters_of_three_or_more() {
        let cleaned = clean_transcript("We are are are ready now.", true, &[], "en");
        assert_eq!(cleaned, "We are ready now.");
    }

    #[test]
    fn custom_vocabulary_handles_punctuation_and_never_spans_across_periods() {
        let vocab = vec![word_entry("Silero VAD"), word_entry("Whisper")];
        let cleaned = clean_transcript("Testing sillero vad, and whispr!", false, &vocab, "en");
        assert_eq!(cleaned, "Testing Silero VAD, and Whisper!");

        let across = clean_transcript("Check silero. Vad works.", false, &vocab, "en");
        assert_eq!(across, "Check silero. Vad works.");
    }

    #[test]
    fn applies_dictionary_replacements_longest_first_and_respects_boundaries() {
        let dict = vec![
            repl_entry("voka", "Voca", false),
            repl_entry("inside", "Inner", false),
            repl_entry("inside page", "Insights page", false),
            repl_entry("cat", "Dog", false),
            word_entry("Voka"),
        ];

        assert_eq!(
            clean_transcript(
                "open voka and open the inside page, please.",
                false,
                &dict,
                "en"
            ),
            "open Voca and open the Insights page, please."
        );

        // Substring safety: "cat" must not corrupt "catalog"
        assert_eq!(
            clean_transcript("Check the cat and the catalog.", false, &dict, "en"),
            "Check the Dog and the catalog."
        );

        // Sentence capitalization preservation when target has no uppercase
        let lower_dict = vec![repl_entry("hello", "greetings", false)];
        assert_eq!(
            clean_transcript("Hello there.", false, &lower_dict, "en"),
            "Greetings there."
        );
    }

    #[test]
    fn respects_case_sensitive_replacements() {
        let dict = vec![repl_entry("API", "REST API", true)];
        assert_eq!(
            clean_transcript("Use api here and API there.", false, &dict, "en"),
            "Use api here and REST API there."
        );
    }
}
