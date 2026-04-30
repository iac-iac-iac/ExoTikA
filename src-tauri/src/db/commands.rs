use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rusqlite::OptionalExtension;
use serde::Serialize;
use tauri::State;

use crate::backup::{maybe_run_automatic_backup, run_scheduled_backup, verify_integrity, BackupRunResult};
use crate::db::pool::DbPool;

const BACKUP_PREFIX: &str = "exo_backup_";

#[derive(Clone)]
pub struct AppDirs {
    pub backup_dir: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfileDto {
    pub display_name: Option<String>,
    pub ui_language: String,
    pub tone_preset: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileDto {
    pub path: String,
    pub file_name: String,
    pub modified_rfc3339: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatusDto {
    pub db_path: String,
    pub app_backup_dir: String,
    pub user_backup_path: Option<String>,
    pub last_run_at: Option<String>,
    pub last_fulfilled_sunday: Option<String>,
    pub local_backups: Vec<BackupFileDto>,
    pub user_backups: Vec<BackupFileDto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsDto {
    pub db_path: String,
    pub app_backup_dir: String,
    pub logs_dir: String,
    pub crash_dir: String,
}

fn list_backups_in_dir(dir: &Path) -> Result<Vec<BackupFileDto>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut files: Vec<(PathBuf, SystemTime)> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_name()?.to_str()?;
            if name.starts_with(BACKUP_PREFIX) && name.ends_with(".db") {
                let mt = fs::metadata(&p).and_then(|m| m.modified()).ok()?;
                Some((p, mt))
            } else {
                None
            }
        })
        .collect();
    files.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    let mut out = Vec::new();
    for (p, mt) in files {
        let modified_rfc3339 = humantime_rfc3339(&mt);
        out.push(BackupFileDto {
            path: p.to_string_lossy().into(),
            file_name: p.file_name().unwrap().to_string_lossy().into(),
            modified_rfc3339,
        });
    }
    Ok(out)
}

fn humantime_rfc3339(t: &SystemTime) -> Option<String> {
    let dt: chrono::DateTime<chrono::Local> = (*t).into();
    Some(dt.to_rfc3339())
}

#[tauri::command]
pub fn data_db_open(app: tauri::AppHandle, pool: State<'_, DbPool>) -> Result<(), String> {
    pool.open()?;
    pool.with_conn(|c| crate::obs::apply_settings_from_db(c))?;
    crate::obs::telemetry::emit_app_started_if_opt_in(&app, &pool)?;
    crate::obs::app_log::log_line("db", "database opened");
    Ok(())
}

#[tauri::command]
pub fn data_schema_version(pool: State<'_, DbPool>) -> Result<i32, String> {
    pool.with_conn(|c| {
        c.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn data_paths(pool: State<'_, DbPool>, dirs: State<'_, AppDirs>) -> Result<PathsDto, String> {
    let parent = pool
        .path()
        .parent()
        .ok_or_else(|| "Database path has no parent directory".to_string())?
        .to_path_buf();
    let logs_dir = parent.join("logs");
    let crash_dir = parent.join("crash");
    Ok(PathsDto {
        db_path: pool.path().to_string_lossy().into(),
        app_backup_dir: dirs.backup_dir.to_string_lossy().into(),
        logs_dir: logs_dir.to_string_lossy().into(),
        crash_dir: crash_dir.to_string_lossy().into(),
    })
}

#[tauri::command]
pub fn data_user_profile_get(pool: State<'_, DbPool>) -> Result<UserProfileDto, String> {
    pool.with_conn(|c| {
        c.query_row(
            "SELECT display_name, ui_language, tone_preset FROM user_profile WHERE id = 1",
            [],
            |r| {
                Ok(UserProfileDto {
                    display_name: r.get(0)?,
                    ui_language: r.get(1)?,
                    tone_preset: r.get(2)?,
                })
            },
        )
        .map_err(|e| e.to_string())
    })
}

#[tauri::command]
pub fn data_backup_status(
    pool: State<'_, DbPool>,
    dirs: State<'_, AppDirs>,
) -> Result<BackupStatusDto, String> {
    let (user_path, last_run_at, last_fulfilled_sunday) = pool.with_conn(|conn| {
        let u = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup.user_path'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let lr = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup.last_run_at'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let lf = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup.last_fulfilled_sunday'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok((u, lr, lf))
    })?;

    let local_backups = list_backups_in_dir(&dirs.backup_dir)?;
    let user_backups = if let Some(ref up) = user_path {
        list_backups_in_dir(Path::new(up))?
    } else {
        Vec::new()
    };

    Ok(BackupStatusDto {
        db_path: pool.path().to_string_lossy().into(),
        app_backup_dir: dirs.backup_dir.to_string_lossy().into(),
        user_backup_path: user_path,
        last_run_at,
        last_fulfilled_sunday,
        local_backups,
        user_backups,
    })
}

#[tauri::command]
pub fn data_backup_set_user_path(
    pool: State<'_, DbPool>,
    path: Option<String>,
) -> Result<(), String> {
    pool.with_conn(|conn| {
        match path {
            None => {
                conn.execute("DELETE FROM settings WHERE key = 'backup.user_path'", [])
                    .map_err(|e| e.to_string())?;
            }
            Some(p) if p.trim().is_empty() => {
                conn.execute("DELETE FROM settings WHERE key = 'backup.user_path'", [])
                    .map_err(|e| e.to_string())?;
            }
            Some(p) => {
                conn.execute(
                    "INSERT INTO settings (key, value) VALUES ('backup.user_path', ?1)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    [&p],
                )
                .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

#[tauri::command]
pub fn data_backup_run_now(
    pool: State<'_, DbPool>,
    dirs: State<'_, AppDirs>,
) -> Result<BackupRunResult, String> {
    let user_path: Option<String> = pool.with_conn(|conn| {
        conn.query_row(
            "SELECT value FROM settings WHERE key = 'backup.user_path'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| e.to_string())
    })?;
    let ud = user_path.as_ref().map(|s| Path::new(s.as_str()));
    pool.with_conn(|conn| run_scheduled_backup(conn, &dirs.backup_dir, ud))
}

#[tauri::command]
pub fn data_backup_tick(
    pool: State<'_, DbPool>,
    dirs: State<'_, AppDirs>,
) -> Result<Option<BackupRunResult>, String> {
    maybe_run_automatic_backup(&pool, &dirs.backup_dir)
}

#[tauri::command]
pub fn data_backup_restore(pool: State<'_, DbPool>, from_path: String) -> Result<(), String> {
    let src = PathBuf::from(from_path.trim());
    verify_integrity(&src)?;
    let dest = pool.path().to_path_buf();
    pool.close()?;
    fs::copy(&src, &dest).map_err(|e| e.to_string())?;
    pool.open()?;
    Ok(())
}
