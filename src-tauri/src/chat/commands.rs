use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;
use tauri::Manager;
use tauri::State;

use crate::auth::storage::{
    delete_openrouter_key, get_openrouter_key, keyring_has_openrouter, store_openrouter_key,
};
use crate::auth::AuthState;
use crate::db::pool::DbPool;
use crate::llm::{
    chat_completion, create_embedding, estimate_usd, list_embedding_models, list_models, usd_to_rub,
    ChatResult, OrModelDto,
};
use crate::memory::palace::{self};
use crate::memory::retrieval::{memory_context_block, microfact_for_user};
use crate::safety::{compose_system_prompt, validate_companion_instructions, PROMPT_VERSION};

/// Shared HTTP client for OpenRouter (timeouts, TLS).
#[derive(Clone)]
pub struct HttpClient(pub reqwest::Client);

fn require_unlock(auth: &AuthState) -> Result<(), String> {
    let s = auth.0.lock().map_err(|e| e.to_string())?;
    if !s.unlocked {
        return Err("Session is locked".into());
    }
    Ok(())
}

fn setting_get(conn: &rusqlite::Connection, key: &str) -> Result<Option<String>, String> {
    let v = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
            r.get::<_, String>(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    Ok(v)
}

fn setting_set(conn: &rusqlite::Connection, key: &str, val: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, val],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LlmKeyStatus {
    pub configured: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSettingsDto {
    pub selected_model_id: Option<String>,
    pub prompt_usd_per_million: Option<f64>,
    pub completion_usd_per_million: Option<f64>,
    pub currency: String,
    pub usd_rub_rate: f64,
    pub dialog_logs_enabled: bool,
    pub tone_preset: String,
    pub companion_instructions: Option<String>,
    pub assistant_display_name: Option<String>,
    /// OpenRouter embedding model id (e.g. text-embedding-3-small route).
    pub embedding_model_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSettingsPatch {
    pub selected_model_id: Option<String>,
    pub prompt_usd_per_million: Option<f64>,
    pub completion_usd_per_million: Option<f64>,
    pub currency: Option<String>,
    pub usd_rub_rate: Option<f64>,
    pub dialog_logs_enabled: Option<bool>,
    pub tone_preset: Option<String>,
    pub companion_instructions: Option<String>,
    pub assistant_display_name: Option<String>,
    pub embedding_model_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatThreadDto {
    pub id: i64,
    pub title: Option<String>,
    pub updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageDto {
    pub id: i64,
    pub thread_id: i64,
    pub role: String,
    pub body: String,
    pub state: String,
    pub created_at: String,
    pub meta_json: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendResultDto {
    pub user_message_id: i64,
    pub assistant_message_id: i64,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub cost_usd: Option<f64>,
    pub cost_rub: Option<f64>,
    pub microfact_shown: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RawNoteDto {
    pub id: i64,
    pub body: String,
    pub created_at: String,
}

// --- Keyring ---

#[tauri::command]
pub fn llm_openrouter_status() -> Result<LlmKeyStatus, String> {
    Ok(LlmKeyStatus {
        configured: keyring_has_openrouter()?,
    })
}

#[tauri::command]
pub fn llm_openrouter_set_key(auth: State<'_, AuthState>, key: String) -> Result<(), String> {
    require_unlock(&auth)?;
    store_openrouter_key(&key)
}

#[tauri::command]
pub fn llm_openrouter_clear_key(auth: State<'_, AuthState>) -> Result<(), String> {
    require_unlock(&auth)?;
    delete_openrouter_key()
}

// --- Models ---

#[tauri::command]
pub async fn llm_models_list(client: State<'_, HttpClient>) -> Result<Vec<OrModelDto>, String> {
    list_models(&client.0).await
}

#[tauri::command]
pub async fn llm_embedding_models_list(
    client: State<'_, HttpClient>,
) -> Result<Vec<OrModelDto>, String> {
    list_embedding_models(&client.0).await
}

// --- Settings ---

#[tauri::command]
pub fn chat_settings_get(pool: State<'_, DbPool>) -> Result<ChatSettingsDto, String> {
    pool.with_conn(|c| {
        let tid = setting_get(c, "chat.selected_model_id")?;
        let ppm = setting_get(c, "chat.model_prompt_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let cpm = setting_get(c, "chat.model_completion_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let currency = setting_get(c, "chat.currency")?.unwrap_or_else(|| "usd".into());
        let usd_rub = setting_get(c, "chat.usd_rub_rate")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(95.0);
        let dialog_logs = setting_get(c, "chat.dialog_logs_enabled")?.as_deref() != Some("0");
        let (tone, companion, assistant_name) = profile_tone_companion_assistant(c);
        let embedding_model_id = palace::resolve_embedding_model(c);
        Ok(ChatSettingsDto {
            selected_model_id: tid,
            prompt_usd_per_million: ppm,
            completion_usd_per_million: cpm,
            currency,
            usd_rub_rate: usd_rub,
            dialog_logs_enabled: dialog_logs,
            tone_preset: tone,
            companion_instructions: companion,
            assistant_display_name: assistant_name,
            embedding_model_id,
        })
    })
}

#[tauri::command]
pub fn chat_settings_set(pool: State<'_, DbPool>, patch: ChatSettingsPatch) -> Result<(), String> {
    pool.with_conn(|c| {
        if let Some(ref id) = patch.selected_model_id {
            if id.trim().is_empty() {
                c.execute("DELETE FROM settings WHERE key = 'chat.selected_model_id'", [])
                    .map_err(|e| e.to_string())?;
            } else {
                setting_set(c, "chat.selected_model_id", id.trim())?;
            }
        }
        if let Some(v) = patch.prompt_usd_per_million {
            setting_set(c, "chat.model_prompt_usd_per_m", &v.to_string())?;
        }
        if let Some(v) = patch.completion_usd_per_million {
            setting_set(c, "chat.model_completion_usd_per_m", &v.to_string())?;
        }
        if let Some(ref cur) = patch.currency {
            setting_set(c, "chat.currency", cur.trim().to_lowercase().as_str())?;
        }
        if let Some(v) = patch.usd_rub_rate {
            if v > 0.0 {
                setting_set(c, "chat.usd_rub_rate", &v.to_string())?;
            }
        }
        if let Some(v) = patch.dialog_logs_enabled {
            setting_set(c, "chat.dialog_logs_enabled", if v { "1" } else { "0" })?;
        }
        if let Some(ref tone) = patch.tone_preset {
            let t = tone.trim();
            if !t.is_empty() {
                c.execute(
                    "UPDATE user_profile SET tone_preset = ?1, updated_at = datetime('now') WHERE id = 1",
                    [t],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        if let Some(ref raw) = patch.companion_instructions {
            let validated = validate_companion_instructions(raw)?;
            if validated.is_empty() {
                c.execute(
                    "UPDATE user_profile SET companion_instructions = NULL, updated_at = datetime('now') WHERE id = 1",
                    [],
                )
                .map_err(|e| e.to_string())?;
            } else {
                c.execute(
                    "UPDATE user_profile SET companion_instructions = ?1, updated_at = datetime('now') WHERE id = 1",
                    [&validated],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        if let Some(ref raw) = patch.assistant_display_name {
            if raw.trim().is_empty() {
                c.execute(
                    "UPDATE user_profile SET assistant_display_name = NULL, updated_at = datetime('now') WHERE id = 1",
                    [],
                )
                .map_err(|e| e.to_string())?;
            } else {
                let validated = validate_assistant_display_name(raw)?;
                c.execute(
                    "UPDATE user_profile SET assistant_display_name = ?1, updated_at = datetime('now') WHERE id = 1",
                    [&validated],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        if let Some(ref raw) = patch.embedding_model_id {
            if raw.trim().is_empty() {
                c.execute("DELETE FROM settings WHERE key = 'chat.embedding_model_id'", [])
                    .map_err(|e| e.to_string())?;
            } else {
                let v = validate_embedding_model_id(raw)?;
                setting_set(c, "chat.embedding_model_id", &v)?;
            }
        }
        Ok(())
    })
}

fn validate_embedding_model_id(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Embedding model id is empty".into());
    }
    if t.chars().count() > 160 {
        return Err("Embedding model id too long (max 160 characters)".into());
    }
    if t.chars().any(|c| c.is_control()) {
        return Err("Embedding model id cannot contain control characters".into());
    }
    Ok(t.to_string())
}

// --- Threads & messages ---

#[tauri::command]
pub fn chat_threads_list(pool: State<'_, DbPool>) -> Result<Vec<ChatThreadDto>, String> {
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare("SELECT id, title, updated_at FROM chat_thread ORDER BY updated_at DESC LIMIT 100")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ChatThreadDto {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    updated_at: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn chat_thread_create(pool: State<'_, DbPool>, title: Option<String>) -> Result<i64, String> {
    pool.with_conn(|c| {
        c.execute(
            "INSERT INTO chat_thread (title, updated_at) VALUES (?1, datetime('now'))",
            [title.as_deref()],
        )
        .map_err(|e| e.to_string())?;
        Ok(c.last_insert_rowid())
    })
}

#[tauri::command]
pub fn chat_messages_list(
    pool: State<'_, DbPool>,
    thread_id: i64,
) -> Result<Vec<ChatMessageDto>, String> {
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT id, thread_id, role, body, state, created_at, meta_json FROM chat_message WHERE thread_id = ?1 ORDER BY id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([thread_id], |r| {
                Ok(ChatMessageDto {
                    id: r.get(0)?,
                    thread_id: r.get(1)?,
                    role: r.get(2)?,
                    body: r.get(3)?,
                    state: r.get(4)?,
                    created_at: r.get(5)?,
                    meta_json: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    })
}

fn memory_enrichment(
    conn: &rusqlite::Connection,
    user_body: &str,
    query_embedding: Option<&[f32]>,
) -> (Option<String>, String) {
    let palace_txt =
        palace::verbatim_context_for_query(conn, user_body, query_embedding, 6, 1800);
    let micro_drawer = palace::microfact_line_from_palace_block(&palace_txt);
    let micro_fact = microfact_for_user(conn, user_body);
    let micro = micro_drawer.or(micro_fact);

    let facts = memory_context_block(conn, user_body, 5, 900);
    let mut sections: Vec<String> = Vec::new();
    if !palace_txt.is_empty() {
        sections.push(format!(
            "Verbatim dialogue memory (palace — exact stored turns, wing / room):\n{}",
            palace_txt
        ));
    }
    if !facts.is_empty() {
        sections.push(format!(
            "Structured profile facts (user-approved summaries):\n{}",
            facts
        ));
    }
    (micro, sections.join("\n\n"))
}

fn profile_tone_companion_assistant(conn: &rusqlite::Connection) -> (String, Option<String>, Option<String>) {
    conn.query_row(
        "SELECT COALESCE(tone_preset, 'warm_support'), companion_instructions, assistant_display_name FROM user_profile WHERE id = 1",
        [],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        },
    )
    .unwrap_or_else(|_| ("warm_support".into(), None, None))
}

fn profile_tone_and_companion(conn: &rusqlite::Connection) -> (String, Option<String>) {
    let (tone, companion, _) = profile_tone_companion_assistant(conn);
    (tone, companion)
}

fn validate_assistant_display_name(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Assistant name is empty".into());
    }
    let count = t.chars().count();
    if count > 48 {
        return Err("Assistant name too long (max 48 characters)".into());
    }
    if t.chars().any(|c| c.is_control()) {
        return Err("Assistant name cannot contain control characters".into());
    }
    Ok(t.to_string())
}

fn append_dialog_log(app: &AppHandle, record: &serde_json::Value) -> Result<(), String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("logs");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("dialog.ndjson");
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    writeln!(f, "{}", serde_json::to_string(record).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn build_openrouter_messages(
    rows: Vec<(String, String, String)>,
    system: String,
) -> Vec<serde_json::Value> {
    let mut m = vec![json!({"role": "system", "content": system})];
    for (role, body, state) in rows {
        match (role.as_str(), state.as_str()) {
            ("user", "draft") | ("user", "queued") => continue,
            (_, "error") => continue,
            ("assistant", s) if s != "answered" => continue,
            ("user", "sent") | ("user", "answered") => {
                m.push(json!({"role": "user", "content": body}));
            }
            ("assistant", "answered") => {
                m.push(json!({"role": "assistant", "content": body}));
            }
            _ => {}
        }
    }
    m
}

fn spawn_palace_drawer_embedding(app: AppHandle, http: reqwest::Client, drawer_id: i64) {
    palace::spawn_drawer_embedding_index(app, http, drawer_id);
}

#[allow(clippy::too_many_arguments)]
fn finish_send(
    app: &AppHandle,
    http: reqwest::Client,
    pool: &DbPool,
    thread_id: i64,
    user_msg_id: i64,
    result: ChatResult,
    ppm: Option<f64>,
    cpm: Option<f64>,
    usd_rub: f64,
    dialog_log: bool,
    microfact: Option<String>,
) -> Result<SendResultDto, String> {
    let cost_usd = estimate_usd(
        result.prompt_tokens,
        result.completion_tokens,
        ppm,
        cpm,
    );
    let cost_rub = cost_usd.map(|u| usd_to_rub(u, usd_rub));
    let cents: Option<i64> = cost_usd.map(|u| (u * 100.0).round() as i64);

    let (asst_id, drawer_id) = pool.with_conn(|c| {
        c.execute(
            "INSERT INTO chat_message (thread_id, role, body, state) VALUES (?1, 'assistant', ?2, 'answered')",
            rusqlite::params![thread_id, result.text],
        )
        .map_err(|e| e.to_string())?;
        let aid = c.last_insert_rowid();
        c.execute(
            "UPDATE chat_message SET state = 'answered' WHERE id = ?1",
            [user_msg_id],
        )
        .map_err(|e| e.to_string())?;
        c.execute(
            "UPDATE chat_thread SET updated_at = datetime('now') WHERE id = ?1",
            [thread_id],
        )
        .map_err(|e| e.to_string())?;
        let meta = json!({
            "userMessageId": user_msg_id,
            "assistantMessageId": aid,
        })
        .to_string();
        c.execute(
            "INSERT INTO usage_ledger (model_id, prompt_tokens, completion_tokens, cost_usd_cents, meta_json)
             VALUES ((SELECT value FROM settings WHERE key = 'chat.selected_model_id'), ?1, ?2, ?3, ?4)",
            rusqlite::params![
                result.prompt_tokens as i64,
                result.completion_tokens as i64,
                cents,
                meta
            ],
        )
        .map_err(|e| e.to_string())?;
        let user_body: String = c
            .query_row(
                "SELECT body FROM chat_message WHERE id = ?1",
                [user_msg_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let drawer_id = match palace::insert_verbatim_turn(
            c,
            thread_id,
            user_msg_id,
            aid,
            &user_body,
            result.text.trim(),
        ) {
            Ok(id) => id,
            Err(e) => {
                eprintln!("ExoTikA: palace insert_verbatim_turn failed: {e}");
                0
            }
        };
        Ok::<(i64, i64), String>((aid, drawer_id))
    })?;

    spawn_palace_drawer_embedding(app.clone(), http, drawer_id);

    if dialog_log {
        let rec = json!({
            "at": chrono::Local::now().to_rfc3339(),
            "threadId": thread_id,
            "userMessageId": user_msg_id,
            "assistantMessageId": asst_id,
            "promptTokens": result.prompt_tokens,
            "completionTokens": result.completion_tokens,
            "promptVersion": PROMPT_VERSION,
        });
        let _ = append_dialog_log(app, &rec);
    }

    crate::obs::telemetry::emit_chat_turn_if_opt_in(
        app,
        pool,
        result.prompt_tokens,
        result.completion_tokens,
    );

    Ok(SendResultDto {
        user_message_id: user_msg_id,
        assistant_message_id: asst_id,
        prompt_tokens: result.prompt_tokens,
        completion_tokens: result.completion_tokens,
        cost_usd,
        cost_rub,
        microfact_shown: microfact,
    })
}

/// Send a new user message and complete the turn via OpenRouter.
#[tauri::command]
pub async fn chat_send(
    app: AppHandle,
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    client: State<'_, HttpClient>,
    thread_id: i64,
    body: String,
) -> Result<SendResultDto, String> {
    require_unlock(&auth)?;
    let body = body.trim().to_string();
    if body.is_empty() {
        return Err("Message is empty".into());
    }

    let api_key = tokio::task::spawn_blocking(|| get_openrouter_key())
        .await
        .map_err(|e| e.to_string())??;
    if api_key.trim().is_empty() {
        return Err("OpenRouter API key is not set".into());
    }

    let embedding_model = pool.with_conn(|c| Ok::<String, String>(palace::resolve_embedding_model(c)))?;
    let query_vec = match tokio::time::timeout(
        std::time::Duration::from_secs(22),
        create_embedding(&client.0, &api_key, embedding_model.as_str(), &body),
    )
    .await
    {
        Ok(Ok(v)) => Some(v),
        Ok(Err(_)) | Err(_) => None,
    };

    let (
        model_id,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        tone_preset,
        companion_instructions,
        microfact,
        memory_ctx,
        history_rows,
        user_msg_id,
    ) = pool.with_conn(|c| {
        let model_id = setting_get(c, "chat.selected_model_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Select a chat model in settings".to_string())?;

        let ppm = setting_get(c, "chat.model_prompt_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let cpm = setting_get(c, "chat.model_completion_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let usd_rub = setting_get(c, "chat.usd_rub_rate")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(95.0);
        let dialog_log = setting_get(c, "chat.dialog_logs_enabled")?.as_deref() != Some("0");

        let (tone_preset, companion_instructions) = profile_tone_and_companion(c);

        let (microfact, memory_ctx) = memory_enrichment(c, &body, query_vec.as_deref());

        c.execute(
            "INSERT INTO chat_message (thread_id, role, body, state) VALUES (?1, 'user', ?2, 'sent')",
            rusqlite::params![thread_id, body],
        )
        .map_err(|e| e.to_string())?;
        let user_msg_id = c.last_insert_rowid();

        let mut stmt = c
            .prepare("SELECT role, body, state FROM chat_message WHERE thread_id = ?1 AND id < ?2 ORDER BY id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params![thread_id, user_msg_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .map_err(|e| e.to_string())?;
        let mut history_rows = Vec::new();
        for row in rows {
            history_rows.push(row.map_err(|e| e.to_string())?);
        }

        Ok::<_, String>((
            model_id,
            ppm,
            cpm,
            usd_rub,
            dialog_log,
            tone_preset,
            companion_instructions,
            microfact,
            memory_ctx,
            history_rows,
            user_msg_id,
        ))
    })?;

    let microfact_line_out = microfact.clone();

    let system = compose_system_prompt(
        tone_preset.as_str(),
        &memory_ctx,
        microfact.as_deref(),
        companion_instructions.as_deref(),
    );

    let mut history_rows = history_rows;
    history_rows.push(("user".into(), body.clone(), "sent".into()));
    let messages = build_openrouter_messages(history_rows, system);

    let res = match chat_completion(&client.0, &api_key, &model_id, messages, None).await {
        Ok(r) => r,
        Err(e) => {
            pool.with_conn(|c| {
                let meta = json!({ "error": e }).to_string();
                c.execute(
                    "UPDATE chat_message SET state = 'queued', meta_json = ?1 WHERE id = ?2",
                    rusqlite::params![meta, user_msg_id],
                )
                .map_err(|e| e.to_string())?;
                Ok::<(), String>(())
            })?;
            return Err(format!("Offline or API error — message saved as queued. {e}"));
        }
    };

    finish_send(
        &app,
        client.0.clone(),
        &pool,
        thread_id,
        user_msg_id,
        res,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        microfact_line_out,
    )
}

/// Retry a user message stuck in `queued` or `error`.
#[tauri::command]
pub async fn chat_retry_message(
    app: AppHandle,
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    client: State<'_, HttpClient>,
    message_id: i64,
) -> Result<SendResultDto, String> {
    require_unlock(&auth)?;
    let api_key = tokio::task::spawn_blocking(|| get_openrouter_key())
        .await
        .map_err(|e| e.to_string())??;
    if api_key.trim().is_empty() {
        return Err("OpenRouter API key is not set".into());
    }

    let (
        model_id,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        tone_preset,
        companion_instructions,
        thread_id,
        body,
        embedding_model,
    ) = pool.with_conn(|c| {
        let (tid, role, st, bdy): (i64, String, String, String) = c.query_row(
            "SELECT thread_id, role, state, body FROM chat_message WHERE id = ?1",
            [message_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        ).map_err(|e| e.to_string())?;
        if role != "user" {
            return Err("Only user messages can be retried".into());
        }
        if st != "queued" && st != "error" {
            return Err("Message is not in queued/error state".into());
        }
        let model_id = setting_get(c, "chat.selected_model_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Select a chat model in settings".to_string())?;
        let ppm = setting_get(c, "chat.model_prompt_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let cpm = setting_get(c, "chat.model_completion_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let usd_rub = setting_get(c, "chat.usd_rub_rate")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(95.0);
        let dialog_log = setting_get(c, "chat.dialog_logs_enabled")?.as_deref() != Some("0");
        let (tone_preset, companion_instructions) = profile_tone_and_companion(c);
        let embedding_model = palace::resolve_embedding_model(c);

        Ok::<_, String>((
            model_id,
            ppm,
            cpm,
            usd_rub,
            dialog_log,
            tone_preset,
            companion_instructions,
            tid,
            bdy,
            embedding_model,
        ))
    })?;

    let query_vec = match tokio::time::timeout(
        std::time::Duration::from_secs(22),
        create_embedding(&client.0, &api_key, embedding_model.as_str(), &body),
    )
    .await
    {
        Ok(Ok(v)) => Some(v),
        Ok(Err(_)) | Err(_) => None,
    };

    let (microfact, memory_ctx) = pool.with_conn(|c| {
        let m = memory_enrichment(c, &body, query_vec.as_deref());
        c.execute(
            "UPDATE chat_message SET state = 'sent', meta_json = NULL WHERE id = ?1",
            [message_id],
        )
        .map_err(|e| e.to_string())?;
        Ok::<_, String>(m)
    })?;

    let mut hist = pool
        .with_conn(|c| {
            let mut s = c
                .prepare("SELECT role, body, state FROM chat_message WHERE thread_id = ?1 AND id < ?2 ORDER BY id ASC")
                .map_err(|e| e.to_string())?;
            let rows = s
                .query_map(rusqlite::params![thread_id, message_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
                })
                .map_err(|e| e.to_string())?;
            let mut history_rows = Vec::new();
            for row in rows {
                history_rows.push(row.map_err(|e| e.to_string())?);
            }
            Ok::<_, String>(history_rows)
        })?;

    hist.push(("user".into(), body, "sent".into()));

    let microfact_line_out = microfact.clone();
    let system = compose_system_prompt(
        tone_preset.as_str(),
        &memory_ctx,
        microfact.as_deref(),
        companion_instructions.as_deref(),
    );

    let messages = build_openrouter_messages(hist, system);

    let res = match chat_completion(&client.0, &api_key, &model_id, messages, None).await {
        Ok(r) => r,
        Err(e) => {
            pool.with_conn(|c| {
                let meta = json!({ "error": e }).to_string();
                c.execute(
                    "UPDATE chat_message SET state = 'queued', meta_json = ?1 WHERE id = ?2",
                    rusqlite::params![meta, message_id],
                )
                .map_err(|e| e.to_string())?;
                Ok::<(), String>(())
            })?;
            return Err(format!("API error — still queued. {e}"));
        }
    };

    finish_send(
        &app,
        client.0.clone(),
        &pool,
        thread_id,
        message_id,
        res,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        microfact_line_out,
    )
}

/// Promote a **draft** user message to `sent` and complete the OpenRouter turn.
#[tauri::command]
pub async fn chat_submit_draft(
    app: AppHandle,
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    client: State<'_, HttpClient>,
    message_id: i64,
) -> Result<SendResultDto, String> {
    require_unlock(&auth)?;
    let api_key = tokio::task::spawn_blocking(|| get_openrouter_key())
        .await
        .map_err(|e| e.to_string())??;
    if api_key.trim().is_empty() {
        return Err("OpenRouter API key is not set".into());
    }

    let (
        model_id,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        tone_preset,
        companion_instructions,
        thread_id,
        body,
        embedding_model,
    ) = pool.with_conn(|c| {
        let (tid, role, st, bdy): (i64, String, String, String) = c
            .query_row(
                "SELECT thread_id, role, state, body FROM chat_message WHERE id = ?1",
                [message_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(|e| e.to_string())?;
        if role != "user" {
            return Err("Only user messages can be submitted".into());
        }
        if st != "draft" {
            return Err("Message is not a draft".into());
        }
        let model_id = setting_get(c, "chat.selected_model_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Select a chat model in settings".to_string())?;
        let ppm = setting_get(c, "chat.model_prompt_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let cpm = setting_get(c, "chat.model_completion_usd_per_m")?
            .and_then(|s| s.parse().ok());
        let usd_rub = setting_get(c, "chat.usd_rub_rate")?
            .and_then(|s| s.parse().ok())
            .unwrap_or(95.0);
        let dialog_log = setting_get(c, "chat.dialog_logs_enabled")?.as_deref() != Some("0");
        let (tone_preset, companion_instructions) = profile_tone_and_companion(c);
        let embedding_model = palace::resolve_embedding_model(c);

        Ok::<_, String>((
            model_id,
            ppm,
            cpm,
            usd_rub,
            dialog_log,
            tone_preset,
            companion_instructions,
            tid,
            bdy,
            embedding_model,
        ))
    })?;

    let query_vec = match tokio::time::timeout(
        std::time::Duration::from_secs(22),
        create_embedding(&client.0, &api_key, embedding_model.as_str(), &body),
    )
    .await
    {
        Ok(Ok(v)) => Some(v),
        Ok(Err(_)) | Err(_) => None,
    };

    let (microfact, memory_ctx) = pool.with_conn(|c| {
        let m = memory_enrichment(c, &body, query_vec.as_deref());
        c.execute(
            "UPDATE chat_message SET state = 'sent' WHERE id = ?1",
            [message_id],
        )
        .map_err(|e| e.to_string())?;
        Ok::<_, String>(m)
    })?;

    let mut hist = pool
        .with_conn(|c| {
            let mut s = c
                .prepare("SELECT role, body, state FROM chat_message WHERE thread_id = ?1 AND id < ?2 ORDER BY id ASC")
                .map_err(|e| e.to_string())?;
            let rows = s
                .query_map(rusqlite::params![thread_id, message_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
                })
                .map_err(|e| e.to_string())?;
            let mut history_rows = Vec::new();
            for row in rows {
                history_rows.push(row.map_err(|e| e.to_string())?);
            }
            Ok::<_, String>(history_rows)
        })?;

    hist.push(("user".into(), body, "sent".into()));

    let microfact_line_out = microfact.clone();
    let system = compose_system_prompt(
        tone_preset.as_str(),
        &memory_ctx,
        microfact.as_deref(),
        companion_instructions.as_deref(),
    );

    let messages = build_openrouter_messages(hist, system);

    let res = match chat_completion(&client.0, &api_key, &model_id, messages, None).await {
        Ok(r) => r,
        Err(e) => {
            pool.with_conn(|c| {
                let meta = json!({ "error": e }).to_string();
                c.execute(
                    "UPDATE chat_message SET state = 'queued', meta_json = ?1 WHERE id = ?2",
                    rusqlite::params![meta, message_id],
                )
                .map_err(|e| e.to_string())?;
                Ok::<(), String>(())
            })?;
            return Err(format!("Offline or API error — message saved as queued. {e}"));
        }
    };

    finish_send(
        &app,
        client.0.clone(),
        &pool,
        thread_id,
        message_id,
        res,
        ppm,
        cpm,
        usd_rub,
        dialog_log,
        microfact_line_out,
    )
}

/// Delete a thread and all its messages.
#[tauri::command]
pub fn chat_thread_delete(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    thread_id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        c.execute("DELETE FROM chat_thread WHERE id = ?1", [thread_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// Delete a user message only while it is still a **draft**.
#[tauri::command]
pub fn chat_draft_delete(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    message_id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let n = c
            .execute(
                "DELETE FROM chat_message WHERE id = ?1 AND role = 'user' AND state = 'draft'",
                [message_id],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Only user drafts can be deleted".into());
        }
        Ok(())
    })
}

// --- Raw notes ---

#[tauri::command]
pub fn raw_notes_list(pool: State<'_, DbPool>) -> Result<Vec<RawNoteDto>, String> {
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare("SELECT id, body, created_at FROM raw_note ORDER BY id DESC LIMIT 500")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(RawNoteDto {
                    id: r.get(0)?,
                    body: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn raw_note_create(pool: State<'_, DbPool>, body: String) -> Result<i64, String> {
    let body = body.trim().to_string();
    if body.is_empty() {
        return Err("Note is empty".into());
    }
    pool.with_conn(|c| {
        c.execute(
            "INSERT INTO raw_note (body) VALUES (?1)",
            [&body],
        )
        .map_err(|e| e.to_string())?;
        Ok(c.last_insert_rowid())
    })
}

/// Copy a raw note into the chat as **draft** (user sends explicitly later).
#[tauri::command]
pub fn raw_note_send_to_chat(
    pool: State<'_, DbPool>,
    note_id: i64,
    thread_id: i64,
) -> Result<i64, String> {
    pool.with_conn(|c| {
        let body: String = c
            .query_row("SELECT body FROM raw_note WHERE id = ?1", [note_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO chat_message (thread_id, role, body, state) VALUES (?1, 'user', ?2, 'draft')",
            rusqlite::params![thread_id, body],
        )
        .map_err(|e| e.to_string())?;
        let mid = c.last_insert_rowid();
        c.execute(
            "UPDATE chat_thread SET updated_at = datetime('now') WHERE id = ?1",
            [thread_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(mid)
    })
}

#[tauri::command]
pub fn raw_note_delete(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    note_id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let n = c
            .execute("DELETE FROM raw_note WHERE id = ?1", [note_id])
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Note not found".into());
        }
        Ok(())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotalsDto {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub cost_usd: Option<f64>,
}

#[tauri::command]
pub fn chat_usage_totals(pool: State<'_, DbPool>) -> Result<UsageTotalsDto, String> {
    pool.with_conn(|c| {
        let pt: i64 = c
            .query_row(
                "SELECT COALESCE(SUM(prompt_tokens), 0) FROM usage_ledger",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let ct: i64 = c
            .query_row(
                "SELECT COALESCE(SUM(completion_tokens), 0) FROM usage_ledger",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let cents: i64 = c
            .query_row(
                "SELECT COALESCE(SUM(cost_usd_cents), 0) FROM usage_ledger",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let cost_usd = if cents != 0 {
            Some(cents as f64 / 100.0)
        } else {
            None
        };
        Ok(UsageTotalsDto {
            prompt_tokens: pt,
            completion_tokens: ct,
            cost_usd,
        })
    })
}
