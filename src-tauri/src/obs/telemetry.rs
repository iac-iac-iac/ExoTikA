use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use serde_json::json;
use tauri::AppHandle;

use crate::db::pool::DbPool;

use super::paths;

static APP_STARTED_SENT: AtomicBool = AtomicBool::new(false);

fn telemetry_opt_in(conn: &Connection) -> bool {
    conn
        .query_row(
            "SELECT value FROM settings WHERE key = 'obs.telemetry_opt_in'",
            [],
            |r| r.get::<_, String>(0),
        )
        .map(|v| v == "1")
        .unwrap_or(false)
}

/// Append one whitelist event as NDJSON under `logs/telemetry_events.ndjson`. No user chat text.
fn append_ndjson(logs_dir: &Path, event: &str, props: serde_json::Value) -> Result<(), String> {
    let path = logs_dir.join("telemetry_events.ndjson");
    let rec = json!({
        "ts": chrono::Local::now().to_rfc3339(),
        "v": env!("CARGO_PKG_VERSION"),
        "event": event,
        "props": props,
    });
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    writeln!(f, "{}", rec).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn emit_app_started_if_opt_in(app: &AppHandle, pool: &DbPool) -> Result<(), String> {
    let logs_dir = paths::logs_dir(app)?;
    pool.with_conn(|c| {
        if !telemetry_opt_in(c) {
            return Ok(());
        }
        if APP_STARTED_SENT.swap(true, Ordering::Relaxed) {
            return Ok(());
        }
        append_ndjson(&logs_dir, "app_started", json!({}))
    })
}

pub fn emit_chat_turn_if_opt_in(
    app: &AppHandle,
    pool: &DbPool,
    prompt_tokens: u32,
    completion_tokens: u32,
) {
    let logs_dir = match paths::logs_dir(app) {
        Ok(p) => p,
        Err(_) => return,
    };
    let _ = pool.with_conn(|c| {
        if !telemetry_opt_in(c) {
            return Ok(());
        }
        append_ndjson(
            &logs_dir,
            "chat_turn_completed",
            json!({
                "promptTokens": prompt_tokens,
                "completionTokens": completion_tokens,
            }),
        )
    });
}
