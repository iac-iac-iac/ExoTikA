use std::fs;
use std::panic;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::json;
use tauri::AppHandle;

use super::redaction::redact_for_crash;

static CRASH_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init(dir: PathBuf) {
    let _ = CRASH_DIR.set(dir);
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        default_hook(info);
        write_panic_report(info);
    }));
}

fn write_panic_report(info: &panic::PanicHookInfo<'_>) {
    let Some(dir) = CRASH_DIR.get() else {
        return;
    };
    let payload = format!("{info}");
    let redacted = redact_for_crash(&payload);
    let name = format!(
        "panic-{}.json",
        chrono::Local::now().format("%Y%m%dT%H%M%S")
    );
    let path = dir.join(name);
    let body = json!({
        "kind": "rust_panic",
        "ts": chrono::Local::now().to_rfc3339(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "redactedSummary": redacted,
    });
    let _ = fs::write(
        path,
        serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".into()),
    );
}

/// Write a frontend error report (already excludes chat; still redacts length).
pub fn write_frontend_error_report(
    app: &AppHandle,
    message: String,
    source: Option<String>,
    lineno: Option<u32>,
    colno: Option<u32>,
    stack: Option<String>,
) -> Result<(), String> {
    let dir = super::paths::crash_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let red_msg = redact_for_crash(&message);
    let red_src = source
        .as_ref()
        .map(|s| redact_for_crash(s))
        .filter(|s| !s.is_empty());
    let red_stack = stack
        .as_ref()
        .map(|s| redact_for_crash(s))
        .filter(|s| !s.is_empty());
    let name = format!(
        "frontend-error-{}.json",
        chrono::Local::now().format("%Y%m%dT%H%M%S")
    );
    let path = dir.join(name);
    let body = json!({
        "kind": "frontend_error",
        "ts": chrono::Local::now().to_rfc3339(),
        "appVersion": env!("CARGO_PKG_VERSION"),
        "message": red_msg,
        "source": red_src,
        "lineno": lineno,
        "colno": colno,
        "stack": red_stack,
    });
    fs::write(
        path,
        serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
