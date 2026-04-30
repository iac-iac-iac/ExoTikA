use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

const BASE: &str = "https://openrouter.ai/api/v1";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrModelDto {
    pub id: String,
    pub name: String,
    /// Price per 1M prompt tokens in USD (if known)
    pub prompt_usd_per_million: Option<f64>,
    /// Price per 1M completion tokens in USD (if known)
    pub completion_usd_per_million: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct ModelsEnvelope {
    data: Vec<serde_json::Value>,
}

/// OpenRouter returns per-token USD strings; convert to per-million for UI.
fn per_token_to_per_million(s: &str) -> Option<f64> {
    let t: f64 = s.parse().ok()?;
    Some(t * 1_000_000.0)
}

pub fn parse_model_row(v: &serde_json::Value) -> Option<OrModelDto> {
    let id = v.get("id")?.as_str()?.to_string();
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(&id)
        .to_string();
    let (pm, cm) = v
        .get("pricing")
        .map(|p| {
            let pt = p
                .get("prompt")
                .and_then(|x| x.as_str())
                .and_then(per_token_to_per_million);
            let ct = p
                .get("completion")
                .and_then(|x| x.as_str())
                .and_then(per_token_to_per_million);
            (pt, ct)
        })
        .unwrap_or((None, None));
    Some(OrModelDto {
        id,
        name,
        prompt_usd_per_million: pm,
        completion_usd_per_million: cm,
    })
}

pub async fn list_models(client: &Client) -> Result<Vec<OrModelDto>, String> {
    list_models_filtered(client, None).await
}

/// Models with `output_modalities` including embeddings (OpenRouter query filter).
pub async fn list_embedding_models(client: &Client) -> Result<Vec<OrModelDto>, String> {
    list_models_filtered(client, Some("embeddings")).await
}

async fn list_models_filtered(
    client: &Client,
    output_modalities: Option<&str>,
) -> Result<Vec<OrModelDto>, String> {
    let url = match output_modalities {
        Some(m) => format!("{BASE}/models?output_modalities={m}"),
        None => format!("{BASE}/models"),
    };
    let res = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "ExoTikA/0.1")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("OpenRouter models HTTP {}", res.status()));
    }
    let env: ModelsEnvelope = res.json().await.map_err(|e| e.to_string())?;
    Ok(env
        .data
        .iter()
        .filter_map(parse_model_row)
        .collect())
}

#[derive(Debug, Deserialize)]
struct ChatChoiceMsg {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatChoiceMsg,
}

#[derive(Debug, Deserialize)]
struct ChatUsage {
    prompt_tokens: Option<u32>,
                      completion_tokens: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
    usage: Option<ChatUsage>,
}

pub struct ChatResult {
    pub text: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
}

pub async fn chat_completion(
    client: &Client,
    api_key: &str,
    model: &str,
    messages: Vec<serde_json::Value>,
    temperature: Option<f64>,
) -> Result<ChatResult, String> {
    let body = json!({
        "model": model,
        "messages": messages,
        "temperature": temperature.unwrap_or(0.7),
    });
    let res = client
        .post(format!("{BASE}/chat/completions"))
        .header(reqwest::header::AUTHORIZATION, format!("Bearer {api_key}"))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header("HTTP-Referer", "https://exotika.local")
        .header("X-Title", "ExoTikA")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let txt = res.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!("OpenRouter chat HTTP {status}: {}", txt.chars().take(500).collect::<String>()));
    }
    let parsed: ChatCompletionResponse =
        serde_json::from_str(&txt).map_err(|e| format!("{e}: {}", txt.chars().take(200).collect::<String>()))?;
    let text = parsed
        .choices
        .first()
        .and_then(|c| c.message.content.as_ref())
        .cloned()
        .unwrap_or_default();
    let pt = parsed.usage.as_ref().and_then(|u| u.prompt_tokens).unwrap_or(0);
    let ct = parsed
        .usage
        .as_ref()
        .and_then(|u| u.completion_tokens)
        .unwrap_or(0);
    Ok(ChatResult {
        text,
        prompt_tokens: pt,
        completion_tokens: ct,
    })
}

#[derive(Debug, Deserialize)]
struct EmbedDatum {
    embedding: Vec<f64>,
}

#[derive(Debug, Deserialize)]
struct EmbeddingsResponse {
    data: Vec<EmbedDatum>,
}

/// OpenRouter `/v1/embeddings` — returns f32 vector for cosine similarity.
pub async fn create_embedding(
    client: &Client,
    api_key: &str,
    model: &str,
    input: &str,
) -> Result<Vec<f32>, String> {
    let body = json!({
        "model": model,
        "input": input,
    });
    let res = client
        .post(format!("{BASE}/embeddings"))
        .header(reqwest::header::AUTHORIZATION, format!("Bearer {api_key}"))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .header("HTTP-Referer", "https://exotika.local")
        .header("X-Title", "ExoTikA")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let txt = res.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() {
        return Err(format!(
            "OpenRouter embeddings HTTP {status}: {}",
            txt.chars().take(500).collect::<String>()
        ));
    }
    let parsed: EmbeddingsResponse =
        serde_json::from_str(&txt).map_err(|e| format!("{e}: {}", txt.chars().take(200).collect::<String>()))?;
    let emb = parsed
        .data
        .first()
        .ok_or_else(|| "No embedding in response".to_string())?;
    Ok(emb.embedding.iter().map(|x| *x as f32).collect())
}
