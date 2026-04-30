use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use crate::llm::chat_completion;
use crate::memory::retrieval::valid_domain;

const EXTRACTOR_PROMPT: &str = include_str!("../../prompts/extractor.md");
/// Safety cap: models may return huge arrays; UI and DB stay bounded.
const MAX_EXTRACT_CANDIDATES: usize = 32;

#[derive(Debug, Deserialize)]
pub struct ExtractItemRaw {
    pub summary: String,
    pub domain: Option<String>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct NormalizedCandidate {
    pub summary: String,
    pub domain: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ExtractEnvelope {
    candidates: Vec<ExtractItemRaw>,
}

fn json_object_slice(s: &str) -> Option<&str> {
    let start = s.find('{')?;
    let end = s.rfind('}')?;
    (end > start).then_some(&s[start..=end])
}

fn language_instruction(ui_language: Option<&str>) -> &'static str {
    let lang = match ui_language {
        Some(s) => {
            let t = s.trim();
            if t.is_empty() {
                return "Language: write each summary and tag in the same language as the user's last message (Russian if unclear).";
            }
            t
        }
        None => {
            return "Language: write each summary and tag in the same language as the user's last message (Russian if unclear).";
        }
    };
    let lc = lang.to_lowercase();
    if lc.starts_with("ru") {
        "Language: write every summary and tag in Russian (Cyrillic), not English."
    } else if lc.starts_with("en") {
        "Language: write every summary and tag in English."
    } else {
        "Language: write each summary and tag in the same language as the user's last message."
    }
}

pub fn parse_extractor_response(raw: &str) -> Result<Vec<NormalizedCandidate>, String> {
    use std::collections::HashSet;

    let slice = json_object_slice(raw).ok_or_else(|| "Extractor returned no JSON object".to_string())?;
    let env: ExtractEnvelope =
        serde_json::from_str(slice).map_err(|e| format!("Extractor JSON: {e}"))?;
    let mut out = Vec::new();
    let mut seen_summaries: HashSet<String> = HashSet::new();
    for item in env.candidates.into_iter().take(MAX_EXTRACT_CANDIDATES) {
        let summary = item.summary.trim();
        if summary.len() < 8 {
            continue;
        }
        let dedupe_key = summary.to_lowercase();
        if !seen_summaries.insert(dedupe_key) {
            continue;
        }
        let domain = item
            .domain
            .as_deref()
            .map(str::trim)
            .filter(|d| valid_domain(d))
            .unwrap_or("other")
            .to_string();
        let tags: Vec<String> = item
            .tags
            .unwrap_or_default()
            .into_iter()
            .filter_map(|t| {
                let t = t.trim().to_lowercase();
                if t.is_empty() {
                    None
                } else {
                    Some(t)
                }
            })
            .take(5)
            .collect();
        out.push(NormalizedCandidate {
            summary: summary.to_string(),
            domain,
            tags,
        });
    }
    Ok(out)
}

pub async fn extract_candidates(
    client: &Client,
    api_key: &str,
    model: &str,
    user_message: &str,
    assistant_message: &str,
    ui_language: Option<&str>,
) -> Result<Vec<NormalizedCandidate>, String> {
    let system = format!(
        "{}\n\n{}",
        EXTRACTOR_PROMPT.trim(),
        language_instruction(ui_language)
    );
    let user_block = format!(
        "Last user message:\n{}\n\nAssistant reply:\n{}",
        user_message.trim(),
        assistant_message.trim()
    );
    let messages = vec![
        json!({ "role": "system", "content": system }),
        json!({ "role": "user", "content": user_block }),
    ];
    let res = chat_completion(client, api_key, model, messages, Some(0.2)).await?;
    parse_extractor_response(&res.text)
}
