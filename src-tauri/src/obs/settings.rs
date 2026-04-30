use rusqlite::Connection;

use super::app_log;

fn get_setting(conn: &Connection, key: &str, default: &str) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [key],
        |r| r.get::<_, String>(0),
    )
    .unwrap_or_else(|_| default.into())
}

/// Called after DB migrations when opening the database.
pub fn apply_settings_from_db(conn: &Connection) -> Result<(), String> {
    let on = get_setting(conn, "obs.app_log_enabled", "1") == "1";
    app_log::set_enabled(on);
    Ok(())
}
