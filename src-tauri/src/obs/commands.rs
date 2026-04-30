use std::fs;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::auth::AuthState;
use crate::db::pool::DbPool;

use super::{app_log, crash, paths};

fn require_unlock(auth: &AuthState) -> Result<(), String> {
    let s = auth.0.lock().map_err(|e| e.to_string())?;
    if !s.unlocked {
        return Err("Session is locked".into());
    }
    Ok(())
}

fn setting_get(conn: &rusqlite::Connection, key: &str) -> Result<Option<String>, String> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [key],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| e.to_string())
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
pub struct ObsSettingsDto {
    pub app_log_enabled: bool,
    pub telemetry_opt_in: bool,
    pub update_auto_install: bool,
    pub update_defer_to_next_launch: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObsSettingsPatch {
    pub app_log_enabled: Option<bool>,
    pub telemetry_opt_in: Option<bool>,
    pub update_auto_install: Option<bool>,
    pub update_defer_to_next_launch: Option<bool>,
}

#[tauri::command]
pub fn obs_settings_get(pool: State<'_, DbPool>) -> Result<ObsSettingsDto, String> {
    pool.with_conn(|c| {
        Ok(ObsSettingsDto {
            app_log_enabled: setting_get(c, "obs.app_log_enabled")?.as_deref() != Some("0"),
            telemetry_opt_in: setting_get(c, "obs.telemetry_opt_in")?.as_deref() == Some("1"),
            update_auto_install: setting_get(c, "obs.update_auto_install")?.as_deref() == Some("1"),
            update_defer_to_next_launch: setting_get(c, "obs.update_defer_to_next_launch")?
                .as_deref()
                != Some("0"),
        })
    })
}

#[tauri::command]
pub fn obs_settings_set(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    patch: ObsSettingsPatch,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        if let Some(v) = patch.app_log_enabled {
            setting_set(c, "obs.app_log_enabled", if v { "1" } else { "0" })?;
            app_log::set_enabled(v);
        }
        if let Some(v) = patch.telemetry_opt_in {
            setting_set(c, "obs.telemetry_opt_in", if v { "1" } else { "0" })?;
        }
        if let Some(v) = patch.update_auto_install {
            setting_set(c, "obs.update_auto_install", if v { "1" } else { "0" })?;
        }
        if let Some(v) = patch.update_defer_to_next_launch {
            setting_set(
                c,
                "obs.update_defer_to_next_launch",
                if v { "1" } else { "0" },
            )?;
        }
        Ok(())
    })
}

#[tauri::command]
pub fn obs_open_logs_folder(app: AppHandle, auth: State<'_, AuthState>) -> Result<(), String> {
    require_unlock(&auth)?;
    let dir = paths::logs_dir(&app)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn obs_clear_logs(app: AppHandle, auth: State<'_, AuthState>) -> Result<(), String> {
    require_unlock(&auth)?;
    let dir = paths::logs_dir(&app)?;
    for name in [
        "app.log",
        "app.log.1",
        "dialog.ndjson",
        "telemetry_events.ndjson",
    ] {
        let p = dir.join(name);
        let _ = fs::remove_file(p);
    }
    Ok(())
}

#[tauri::command]
pub fn obs_report_js_error(
    app: AppHandle,
    auth: State<'_, AuthState>,
    message: String,
    source: Option<String>,
    lineno: Option<u32>,
    colno: Option<u32>,
    stack: Option<String>,
) -> Result<(), String> {
    require_unlock(&auth)?;
    crash::write_frontend_error_report(&app, message, source, lineno, colno, stack)?;
    Ok(())
}
