use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;

use super::migrate::run_migrations;

pub struct DbPool {
    path: PathBuf,
    conn: Mutex<Option<Connection>>,
}

impl DbPool {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            conn: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn open(&self) -> Result<(), String> {
        let mut guard = self.conn.lock().map_err(|e| e.to_string())?;
        if guard.is_some() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(&self.path).map_err(|e| e.to_string())?;
        conn
            .execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| e.to_string())?;
        run_migrations(&conn)?;
        *guard = Some(conn);
        Ok(())
    }

    pub fn close(&self) -> Result<(), String> {
        let mut guard = self.conn.lock().map_err(|e| e.to_string())?;
        *guard = None;
        Ok(())
    }

    pub fn with_conn<T, F: FnOnce(&Connection) -> Result<T, String>>(&self, f: F) -> Result<T, String> {
        let guard = self.conn.lock().map_err(|e| e.to_string())?;
        let c = guard.as_ref().ok_or("Database is not open")?;
        f(c)
    }
}
