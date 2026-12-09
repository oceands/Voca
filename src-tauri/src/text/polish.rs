use std::sync::OnceLock;
use std::time::{Duration, Instant};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;

use crate::settings::{AdvancedSettings, AppSettings};

const CONNECT_TIMEOUT_SECS: u64 = 5;
const REQUEST_TIMEOUT_SECS: u64 = 10;
const POOL_IDLE_TIMEOUT_SECS: u64 = 60;

static HTTP_CLIENT: OnceLock<Client> = OnceLock::new();

fn shared_http_client() -> &'static Client {
    HTTP_CLIENT.get_or_init(|| {
        Client::builder()
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
            .pool_idle_timeout(Duration::from_secs(POOL_IDLE_TIMEOUT_SECS))
            .user_agent("Voca/0.1.0")
            .build()
            .expect("valid HTTP client configuration")
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Type)]
#[serde(rename_all = "camelCase")]
pub struct LlmTestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub message: String,
    pub sample: Option<String>,
}

pub fn normalize_chat_completions_url(base_url: &str) -> Result<String, String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Base URL cannot be empty".to_string());
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("Base URL must start with http:// or https://".to_string());
    }
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/chat/completions"))
    }
}

pub fn build_system_prompt(
    preset: &str,
    custom_prompt: &str,
    target_app: Option<&str>,
    context_aware: bool,
    dictionary_terms: &[String],
) -> String {
    let base = match preset.trim().to_ascii_lowercase().as_str() {
        "email" => concat!(
            "You rewrite raw voice dictation into a crisp, polite, well-structured professional email. ",
            "Fix grammar, punctuation, and spoken self-corrections while preserving the speaker's original language and intent. ",
            "Return ONLY the polished email text without commentary or surrounding quotes."
        ),
        "bullets" => concat!(
            "You convert raw voice dictation into concise, scannable markdown bullet points (`- `). ",
            "Fix grammar and spoken self-corrections while preserving the speaker's original language and facts. ",
            "Return ONLY the bullet list without commentary or surrounding quotes."
        ),
        "custom" => {
            let custom = custom_prompt.trim();
            if custom.is_empty() {
                concat!(
                    "You clean and punctuate raw voice dictation. Fix grammar, capitalization, punctuation, ",
                    "and spoken self-corrections while preserving the original language and meaning. ",
                    "Return ONLY the polished text without commentary or surrounding quotes."
                )
            } else {
                custom
            }
        }
        _ => concat!(
            "You clean and punctuate raw voice dictation. Fix grammar, capitalization, punctuation, ",
            "and spoken self-corrections while preserving the original language and meaning. ",
            "Return ONLY the polished text without commentary or surrounding quotes."
        ),
    };

    let mut prompt = base.to_string();

    if context_aware {
        if let Some(app_name) = target_app.map(str::trim) {
            if !app_name.is_empty() && !app_name.eq_ignore_ascii_case("unknown") {
                prompt.push_str(&format!(
                    "\nActive application: {app_name}. Adapt formatting and tone naturally for this context while keeping the output concise."
                ));
            }
        }
    }

    let mut unique_terms: Vec<String> = Vec::new();
    let mut seen_lower: Vec<String> = Vec::new();
    for raw in dictionary_terms {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_lowercase();
        if seen_lower.contains(&lower) {
            continue;
        }
        seen_lower.push(lower);
        unique_terms.push(trimmed.to_string());
        if unique_terms.len() >= 40 {
            break;
        }
    }

    if !unique_terms.is_empty() {
        prompt.push_str(&format!(
            "\nPreserve these exact spellings and terms when they appear: {}.",
            unique_terms.join(", ")
        ));
    }

    prompt
}

pub fn parse_chat_completion_response(body: &str) -> Result<String, String> {
    let parsed: Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid LLM JSON response: {e}"))?;
    let content = parsed
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("");

    if content.is_empty() {
        return Err("LLM returned an empty response".to_string());
    }

    Ok(content.to_string())
}

pub fn is_configured(adv: &AdvancedSettings) -> bool {
    if !adv.llm_polish_enabled {
        return false;
    }
    let has_endpoint = adv
        .llm_endpoint
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let has_model = adv
        .llm_model
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let has_key = adv
        .llm_api_key
        .as_deref()
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());

    has_endpoint && has_model && has_key
}

fn extract_safe_api_error(status: reqwest::StatusCode, body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = val
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .map(str::trim)
        {
            if !msg.is_empty() {
                let clipped: String = msg.chars().take(160).collect();
                return format!("HTTP {} — {clipped}", status.as_u16());
            }
        }
    }
    format!("HTTP {}", status.as_u16())
}

async fn send_chat_completion(
    endpoint: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_text: &str,
) -> Result<String, String> {
    let url = normalize_chat_completions_url(endpoint)?;
    let model = model.trim();
    if model.is_empty() {
        return Err("Model ID cannot be empty".to_string());
    }
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API key is required".to_string());
    }

    let payload = json!({
        "model": model,
        "temperature": 0.1,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_text }
        ]
    });

    let body_bytes = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed to serialize LLM request payload: {e}"))?;

    let resp = shared_http_client()
        .post(&url)
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .bearer_auth(key)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body_bytes)
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "Request timed out after 10s".to_string()
            } else if e.is_connect() {
                "Could not reach API endpoint (check Base URL or internet connection)".to_string()
            } else {
                format!("Request error: {e}")
            }
        })?;

    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading response body: {e}"))?;

    if !status.is_success() {
        return Err(extract_safe_api_error(status, &body));
    }

    parse_chat_completion_response(&body)
}

pub async fn polish_transcript(
    cfg: &AppSettings,
    transcript: &str,
    target_app: Option<&str>,
) -> Result<String, String> {
    if !is_configured(&cfg.advanced) {
        return Err("AI Polish is not enabled or missing endpoint, model, or API key".to_string());
    }

    let endpoint = cfg.advanced.llm_endpoint.as_deref().unwrap_or_default();
    let model = cfg.advanced.llm_model.as_deref().unwrap_or_default();
    let api_key = cfg.advanced.llm_api_key.as_deref().unwrap_or_default();
    let dictionary_terms = cfg.dictionary_target_words();
    let system_prompt = build_system_prompt(
        &cfg.advanced.llm_prompt_preset,
        &cfg.advanced.llm_custom_prompt,
        target_app,
        cfg.advanced.experimental.context_aware_formatting,
        &dictionary_terms,
    );

    send_chat_completion(endpoint, model, api_key, &system_prompt, transcript).await
}

pub async fn test_connection(endpoint: &str, model: &str, api_key: &str) -> LlmTestResult {
    let started = Instant::now();
    let res = send_chat_completion(
        endpoint,
        model,
        api_key,
        "You are a connection check. Reply with only the two letters OK.",
        "ping",
    )
    .await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match res {
        Ok(sample) => LlmTestResult {
            ok: true,
            latency_ms,
            message: format!("Connected ({latency_ms} ms)"),
            sample: Some(sample),
        },
        Err(err) => LlmTestResult {
            ok: false,
            latency_ms,
            message: err,
            sample: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_chat_completions_urls() {
        assert_eq!(
            normalize_chat_completions_url("https://api.groq.com/openai/v1").unwrap(),
            "https://api.groq.com/openai/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("https://api.openai.com/v1/").unwrap(),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url(
                "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions/"
            )
            .unwrap(),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert!(normalize_chat_completions_url("").is_err());
        assert!(normalize_chat_completions_url("ftp://example.com").is_err());
    }

    #[test]
    fn selects_preset_prompts_and_appends_context_and_dictionary() {
        let terms: Vec<String> = (1..=45).map(|i| format!("Term{i}")).collect();
        let email = build_system_prompt("email", "", Some("Slack"), true, &terms);
        assert!(email.to_lowercase().contains("email"));
        assert!(email.contains("Active application: Slack"));
        assert!(email
            .contains("Preserve these exact spellings and terms when they appear: Term1, Term2"));
        assert!(email.contains("Term40"));
        assert!(!email.contains("Term41"));

        let bullets = build_system_prompt("bullets", "", Some("Unknown"), true, &[]);
        assert!(bullets.to_lowercase().contains("bullet"));
        assert!(!bullets.contains("Active application:"));
        assert!(!bullets.contains("Preserve these exact spellings"));

        let custom = build_system_prompt(
            "custom",
            "Keep uppercase acronyms.",
            Some("Notion"),
            false,
            &["Voca".to_string()],
        );
        assert!(custom.starts_with("Keep uppercase acronyms."));
        assert!(custom.contains("Preserve these exact spellings and terms when they appear: Voca."));
    }

    #[test]
    fn parses_chat_completion_and_rejects_empty_output() {
        let ok_body = r#"{"choices":[{"message":{"content":"  Hello, world!  "}}]}"#;
        assert_eq!(
            parse_chat_completion_response(ok_body).unwrap(),
            "Hello, world!"
        );

        let empty_body = r#"{"choices":[{"message":{"content":"   \n "}}]}"#;
        assert!(parse_chat_completion_response(empty_body).is_err());

        let missing_body = r#"{"choices":[]}"#;
        assert!(parse_chat_completion_response(missing_body).is_err());
    }
}
