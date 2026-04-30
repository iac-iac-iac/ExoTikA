use rusqlite::Connection;

const MIGRATION_1_SQL: &str = include_str!("../../db/migrations/0001_initial.sql");
const MIGRATION_2_SQL: &str = include_str!("../../db/migrations/0002_chat_message_states.sql");

const MIGRATION_3_SQL: &str = include_str!("../../db/migrations/0003_memory_phase4.sql");
const MIGRATION_4_SQL: &str = include_str!("../../db/migrations/0004_fts5_delete_fix.sql");
const MIGRATION_5_SQL: &str = include_str!("../../db/migrations/0005_memory_expand_domains.sql");
const MIGRATION_6_SQL: &str = include_str!("../../db/migrations/0006_companion_instructions.sql");
const MIGRATION_7_SQL: &str = include_str!("../../db/migrations/0007_assistant_display_name.sql");
const MIGRATION_8_SQL: &str = include_str!("../../db/migrations/0008_memory_palace_verbatim.sql");

pub fn run_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )
    .map_err(|e| e.to_string())?;
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 1 {
        conn.execute_batch(MIGRATION_1_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (1)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 2 {
        conn.execute_batch(MIGRATION_2_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (2)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 3 {
        conn.execute_batch(MIGRATION_3_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (3)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 4 {
        conn.execute_batch(MIGRATION_4_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (4)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 5 {
        conn.execute_batch(MIGRATION_5_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (5)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 6 {
        conn.execute_batch(MIGRATION_6_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (6)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 7 {
        conn.execute_batch(MIGRATION_7_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (7)", [])
            .map_err(|e| e.to_string())?;
    }
    let current: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if current < 8 {
        conn.execute_batch(MIGRATION_8_SQL)
            .map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO schema_migrations (version) VALUES (8)", [])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn migration_applies_and_idempotent() {
        let tmp = tempfile::tempdir().unwrap();

        let p = tmp.path().join("t.db");
        {
            let c = Connection::open(&p).unwrap();
            run_migrations(&c).unwrap();
            let v: i32 = c
                .query_row(
                    "SELECT MAX(version) FROM schema_migrations",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(v, 8);
            let n: i32 = c
                .query_row("SELECT COUNT(*) FROM user_profile WHERE id = 1", [], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 1);
        }
        {
            let c = Connection::open(&p).unwrap();
            run_migrations(&c).unwrap();
            let v: i32 = c
                .query_row(
                    "SELECT MAX(version) FROM schema_migrations",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(v, 8);
        }
    }

    #[test]
    fn memory_soft_forget_runs_without_sql_error() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("forget.db");
        let c = Connection::open(&p).unwrap();
        run_migrations(&c).unwrap();
        c.execute(
            "INSERT INTO memory_fact (domain, summary) VALUES ('other', 'row for fts forget')",
            [],
        )
        .unwrap();
        let id = c.last_insert_rowid();
        c.execute(
            "UPDATE memory_fact SET forgotten_at = datetime('now') WHERE id = ?1",
            [id],
        )
        .expect("forget must not error on FTS trigger");
    }
}
