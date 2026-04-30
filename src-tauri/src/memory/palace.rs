//! Verbatim memory hierarchy (wing → room → drawer) plus FTS + optional embedding index (OpenRouter).

use rusqlite::{Connection, OptionalExtension, Result as SqlResult};
use tauri::AppHandle;
use tauri::Manager;

use super::retrieval::fts_match_query;

/// Default embedding model on OpenRouter (dimensions must match stored `dim`).
pub const OPENROUTER_EMBEDDING_MODEL: &str = "openai/text-embedding-3-small";

/// OpenRouter embedding model from settings, or [`OPENROUTER_EMBEDDING_MODEL`].
pub fn resolve_embedding_model(conn: &Connection) -> String {
    conn.query_row(
        "SELECT value FROM settings WHERE key = 'chat.embedding_model_id'",
        [],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| OPENROUTER_EMBEDDING_MODEL.to_string())
}

/// Background embedding index for a drawer (verbatim body). Uses current [`resolve_embedding_model`].
pub fn spawn_drawer_embedding_index(app: AppHandle, http: reqwest::Client, drawer_id: i64) {
    if drawer_id <= 0 {
        return;
    }
    tokio::spawn(async move {
        let key = match tokio::task::spawn_blocking(crate::auth::storage::get_openrouter_key).await {
            Ok(Ok(k)) if !k.trim().is_empty() => k,
            _ => return,
        };
        let Some(pool) = app.try_state::<crate::db::pool::DbPool>() else {
            return;
        };
        let Ok((body, model_id)) = pool.with_conn(|c| {
            let b: String = c
                .query_row(
                    "SELECT body FROM memory_drawer WHERE id = ?1",
                    [drawer_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            let m = resolve_embedding_model(c);
            Ok::<_, String>((b, m))
        }) else {
            return;
        };
        let Ok(vec) = crate::llm::create_embedding(&http, &key, model_id.as_str(), &body).await else {
            return;
        };
        let _ = pool.with_conn(|c| store_drawer_embedding(c, drawer_id, model_id.as_str(), &vec));
    });
}

#[derive(Debug, Clone)]
struct DrawerHit {
    id: i64,
    body: String,
    wing: String,
    room: String,
    score: f32,
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0f32;
    let mut na = 0f32;
    let mut nb = 0f32;
    for i in 0..a.len() {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    let d = na.sqrt() * nb.sqrt();
    if d == 0.0 {
        0.0
    } else {
        dot / d
    }
}

fn f32_vec_to_blob(v: &[f32]) -> Vec<u8> {
    let mut b = Vec::with_capacity(v.len() * 4);
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b
}

fn blob_to_f32_vec(blob: &[u8]) -> Option<Vec<f32>> {
    if blob.len() % 4 != 0 {
        return None;
    }
    let mut v = Vec::with_capacity(blob.len() / 4);
    for chunk in blob.chunks_exact(4) {
        v.push(f32::from_le_bytes(chunk.try_into().ok()?));
    }
    Some(v)
}

fn clamp_snippet(s: &str, max_chars: usize) -> String {
    let t = s.trim().replace('\n', " ");
    if t.chars().count() <= max_chars {
        t
    } else {
        let end = t.char_indices().nth(max_chars).map(|(i, _)| i).unwrap_or(t.len());
        format!("{}…", t.get(..end).unwrap_or(&t).trim_end())
    }
}

/// Resolve or create a [memory_room] scoped to this chat thread (under wing id 1 / General).
pub fn get_or_create_thread_room(conn: &Connection, thread_id: i64) -> Result<i64, String> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM memory_room WHERE thread_id = ?1",
            [thread_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let title: Option<String> = conn
        .query_row("SELECT title FROM chat_thread WHERE id = ?1", [thread_id], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()
        .map_err(|e| e.to_string())?
        .flatten();
    let name = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Thread {}", thread_id));

    conn.execute(
        "INSERT INTO memory_room (wing_id, thread_id, name, sort_order) VALUES (1, ?1, ?2, 0)",
        rusqlite::params![thread_id, name],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

/// Persist one **verbatim** user+assistant turn; replaces prior row for the same `user_message_id`.
pub fn insert_verbatim_turn(
    conn: &Connection,
    thread_id: i64,
    user_message_id: i64,
    assistant_message_id: i64,
    user_body: &str,
    assistant_body: &str,
) -> Result<i64, String> {
    conn.execute(
        "DELETE FROM memory_drawer WHERE user_message_id = ?1",
        [user_message_id],
    )
    .map_err(|e| e.to_string())?;

    let room_id = get_or_create_thread_room(conn, thread_id)?;
    let body = format!(
        "User:\n{}\n\nAssistant:\n{}",
        user_body.trim(),
        assistant_body.trim()
    );
    conn.execute(
        "INSERT INTO memory_drawer (room_id, source_type, thread_id, user_message_id, assistant_message_id, body, updated_at)
         VALUES (?1, 'chat_turn', ?2, ?3, ?4, ?5, datetime('now'))",
        rusqlite::params![room_id, thread_id, user_message_id, assistant_message_id, body],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

fn search_drawers_fts(conn: &Connection, q: &str, limit: i64) -> SqlResult<Vec<DrawerHit>> {
    let Some(expr) = fts_match_query(q) else {
        return Ok(vec![]);
    };
    let mut stmt = conn.prepare(
        "SELECT d.id, d.body, w.name, r.name
         FROM memory_drawer_fts AS f
         JOIN memory_drawer AS d ON d.id = f.rowid
         JOIN memory_room AS r ON r.id = d.room_id
         JOIN memory_wing AS w ON w.id = r.wing_id
         WHERE f MATCH ?1
         ORDER BY rank
         LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![expr, limit], |r| {
            Ok(DrawerHit {
                id: r.get(0)?,
                body: r.get(1)?,
                wing: r.get(2)?,
                room: r.get(3)?,
                score: 0.0,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;
    Ok(rows)
}

fn search_drawers_semantic(
    conn: &Connection,
    query: &[f32],
    scan_limit: i64,
    out_limit: usize,
) -> SqlResult<Vec<DrawerHit>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.body, e.vector, w.name, r.name
         FROM memory_drawer d
         INNER JOIN memory_drawer_embedding e ON e.drawer_id = d.id
         INNER JOIN memory_room r ON r.id = d.room_id
         INNER JOIN memory_wing w ON w.id = r.wing_id
         ORDER BY d.id DESC
         LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([scan_limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Vec<u8>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<SqlResult<Vec<_>>>()?;

    let mut scored: Vec<DrawerHit> = Vec::new();
    for (id, body, blob, wing, room) in rows {
        if let Some(vec) = blob_to_f32_vec(&blob) {
            if vec.len() == query.len() {
                let score = cosine_similarity(query, &vec);
                scored.push(DrawerHit {
                    id,
                    body,
                    wing,
                    room,
                    score,
                });
            }
        }
    }
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(out_limit);
    Ok(scored)
}

pub fn store_drawer_embedding(
    conn: &Connection,
    drawer_id: i64,
    model_id: &str,
    vector: &[f32],
) -> Result<(), String> {
    let dim = vector.len() as i64;
    let blob = f32_vec_to_blob(vector);
    conn.execute(
        "INSERT INTO memory_drawer_embedding (drawer_id, model_id, dim, vector) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(drawer_id) DO UPDATE SET model_id = excluded.model_id, dim = excluded.dim, vector = excluded.vector",
        rusqlite::params![drawer_id, model_id, dim, blob],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Ranked verbatim snippets for the system prompt (semantic first when `query_embedding` is set, then FTS).
pub fn verbatim_context_for_query(
    conn: &Connection,
    user_turn: &str,
    query_embedding: Option<&[f32]>,
    cap_snippets: usize,
    max_chars: usize,
) -> String {
    let mut seen: std::collections::HashSet<i64> = std::collections::HashSet::new();
    let mut ordered: Vec<DrawerHit> = Vec::new();

    // Bound work per chat turn: scanning thousands of embedding blobs blocks the UI thread.
    const SEMANTIC_SCAN_CAP: i64 = 256;
    if let Some(q) = query_embedding {
        if let Ok(mut sem) = search_drawers_semantic(conn, q, SEMANTIC_SCAN_CAP, cap_snippets) {
            for h in sem.drain(..) {
                if ordered.len() >= cap_snippets {
                    break;
                }
                if seen.insert(h.id) {
                    ordered.push(h);
                }
            }
        }
    }

    if ordered.len() < cap_snippets {
        let need = (cap_snippets - ordered.len()) as i64;
        if let Ok(fts) = search_drawers_fts(conn, user_turn, need.max(12)) {
            for h in fts {
                if ordered.len() >= cap_snippets {
                    break;
                }
                if seen.insert(h.id) {
                    ordered.push(h);
                }
            }
        }
    }

    if ordered.is_empty() {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT d.id, d.body, w.name, r.name
             FROM memory_drawer d
             JOIN memory_room r ON r.id = d.room_id
             JOIN memory_wing w ON w.id = r.wing_id
             ORDER BY d.id DESC
             LIMIT 3",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(DrawerHit {
                    id: r.get(0)?,
                    body: r.get(1)?,
                    wing: r.get(2)?,
                    room: r.get(3)?,
                    score: 0.0,
                })
            }) {
                for row in rows.flatten() {
                    if seen.insert(row.id) {
                        ordered.push(row);
                    }
                }
            }
        }
    }

    let mut out = String::new();
    for h in ordered.into_iter().take(cap_snippets) {
        let snippet = clamp_snippet(&h.body, 520);
        let line = format!("- [{} / {}] {}\n", h.wing, h.room, snippet);
        if out.len() + line.len() > max_chars {
            break;
        }
        out.push_str(&line);
    }
    out.trim_end().to_string()
}

/// Short UI line from an already-built Palace context block (avoids a second semantic scan).
pub fn microfact_line_from_palace_block(block: &str) -> Option<String> {
    block
        .lines()
        .find(|l| l.starts_with("- ["))
        .map(|l| clamp_snippet(l.trim_start_matches('-').trim(), 220))
}
