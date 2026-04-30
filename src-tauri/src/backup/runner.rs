use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::Local;
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};

use super::schedule::{backup_auto_defer_morning_sunday, backup_is_due, sunday_of_week_containing};
use crate::db::pool::DbPool;

const BACKUP_PREFIX: &str = "exo_backup_";

pub fn hot_backup_to_file(src: &Connection, dest_dir: &Path, label: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let stamp = Local::now();
    let fname = format!(
        "{}{}_{}.db",
        BACKUP_PREFIX,
        stamp.format("%Y%m%d_%H%M%S"),
        label
    );
    let dest_path = dest_dir.join(fname);
    let mut dst = Connection::open(&dest_path).map_err(|e| e.to_string())?;
    let bak = rusqlite::backup::Backup::new(src, &mut dst).map_err(|e| e.to_string())?;
    bak.run_to_completion(256, std::time::Duration::from_millis(100), None)
        .map_err(|e| e.to_string())?;
    verify_integrity(&dest_path)?;
    Ok(dest_path)
}

pub fn verify_integrity(db_path: &Path) -> Result<(), String> {
    let c = Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .map_err(|e| e.to_string())?;
    let ok: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if ok != "ok" {
        return Err(format!("integrity_check: {ok}"));
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

pub fn write_manifest(backup_path: &Path) -> Result<(), String> {
    let hash = sha256_file(backup_path)?;
    let mf = backup_path.with_extension("db.sha256");
    fs::write(
        &mf,
        format!(
            "{hash}  {}\n",
            backup_path.file_name().unwrap().to_string_lossy()
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Keep at most `keep` newest backup files by modified time.
pub fn rotate_dir(dir: &Path, keep: usize) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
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
    files.sort_by_key(|(_, t)| *t);
    let to_remove = files.len().saturating_sub(keep);
    for (p, _) in files.iter().take(to_remove) {
        let _ = fs::remove_file(p);
        let _ = fs::remove_file(p.with_extension("db.sha256"));
    }
    Ok(())
}

fn parse_fulfilled(s: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRunResult {
    pub paths: Vec<String>,
    pub fulfilled_sunday: String,
}

pub fn run_scheduled_backup(
    conn: &Connection,
    app_backup_dir: &Path,
    user_dir: Option<&Path>,
) -> Result<BackupRunResult, String> {
    let target_sunday = sunday_of_week_containing(Local::now().date_naive());
    let ymd = target_sunday.format("%Y-%m-%d").to_string();
    fs::create_dir_all(app_backup_dir).map_err(|e| e.to_string())?;

    let mut paths = Vec::new();

    let p1 = hot_backup_to_file(conn, app_backup_dir, "local")?;
    write_manifest(&p1)?;
    paths.push(p1.to_string_lossy().into());
    rotate_dir(app_backup_dir, 3)?;

    if let Some(ud) = user_dir {
        if !ud.as_os_str().is_empty() {
            fs::create_dir_all(ud).map_err(|e| e.to_string())?;
            let p2 = hot_backup_to_file(conn, ud, "user")?;
            write_manifest(&p2)?;
            paths.push(p2.to_string_lossy().into());
            rotate_dir(ud, 3)?;
        }
    }

    let now = Local::now().to_rfc3339();
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('backup.last_fulfilled_sunday', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&ymd],
    )
    .map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('backup.last_run_at', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [&now],
    )
    .map_err(|e| e.to_string())?;

    Ok(BackupRunResult {
        paths,
        fulfilled_sunday: ymd,
    })
}

pub fn maybe_run_automatic_backup(
    pool: &DbPool,
    app_backup_dir: &Path,
) -> Result<Option<BackupRunResult>, String> {
    let (user_path, last_fulfilled): (Option<String>, Option<String>) = pool.with_conn(|conn| {
        let u = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup.user_path'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let l = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'backup.last_fulfilled_sunday'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok((u, l))
    })?;

    let lf = last_fulfilled.as_deref().and_then(parse_fulfilled);
    let now = Local::now();
    if !backup_is_due(now, lf) {
        return Ok(None);
    }
    if backup_auto_defer_morning_sunday(now) {
        return Ok(None);
    }

    let ud = user_path.as_ref().map(|s| Path::new(s.as_str()));
    pool.with_conn(|conn| run_scheduled_backup(conn, app_backup_dir, ud))
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn rotate_keeps_newest_three_dbs() {
        let d = tempdir().unwrap();
        for i in 0..5u8 {
            let p = d.path().join(format!("{BACKUP_PREFIX}x{i}.db"));
            fs::write(&p, "x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        rotate_dir(d.path(), 3).unwrap();
        let n = fs::read_dir(d.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|x| {
                x.path()
                    .extension()
                    .is_some_and(|ext| ext == "db")
            })
            .count();
        assert_eq!(n, 3);
    }
}
