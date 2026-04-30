use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::AppHandle;
use tauri::State;

use crate::auth::storage::get_openrouter_key;
use crate::auth::AuthState;
use crate::chat::HttpClient;
use crate::db::pool::DbPool;
use crate::memory::extract::extract_candidates;
use crate::memory::palace;
use crate::memory::retrieval::{self, valid_domain, RankedFact};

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

fn ensure_tag(conn: &rusqlite::Connection, name: &str) -> Result<i64, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Tag name is empty".into());
    }
    conn.execute("INSERT OR IGNORE INTO tag (name) VALUES (?1)", [n])
        .map_err(|e| e.to_string())?;
    let id: i64 = conn
        .query_row("SELECT id FROM tag WHERE name = ?1", [n], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    Ok(id)
}

fn fact_tags(conn: &rusqlite::Connection, fact_id: i64) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.name FROM tag t
             JOIN memory_fact_tag mft ON mft.tag_id = t.id
             WHERE mft.fact_id = ?1 ORDER BY t.name",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([fact_id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(rows)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryFactDto {
    pub id: i64,
    pub domain: String,
    pub summary: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub source_message_id: Option<i64>,
    pub forgotten_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub tags: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryCandidateDto {
    pub id: i64,
    pub proposed_summary: String,
    pub domain: Option<String>,
    pub source_message_id: Option<i64>,
    pub status: String,
    pub created_at: String,
    pub detail_json: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEventDto {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: i64,
    pub action: String,
    pub detail_json: Option<String>,
    pub created_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySearchHitDto {
    pub id: i64,
    pub domain: String,
    pub summary: String,
}

fn map_ranked(h: RankedFact) -> MemorySearchHitDto {
    MemorySearchHitDto {
        id: h.id,
        domain: h.domain,
        summary: h.summary,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryTagDto {
    pub id: i64,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryAcceptPatch {
    pub domain: String,
    pub summary: Option<String>,
    pub tags: Option<Vec<String>>,
}

fn row_to_fact_dto(conn: &rusqlite::Connection, id: i64) -> Result<MemoryFactDto, String> {
    let (
        domain,
        summary,
        valid_from,
        valid_to,
        source_message_id,
        forgotten_at,
        created_at,
        updated_at,
    ): (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<i64>,
        Option<String>,
        String,
        String,
    ) = conn
        .query_row(
            "SELECT domain, summary, valid_from, valid_to, source_message_id, forgotten_at, created_at, updated_at
             FROM memory_fact WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .map_err(|e| e.to_string())?;
    let tags = fact_tags(conn, id)?;
    Ok(MemoryFactDto {
        id,
        domain,
        summary,
        valid_from,
        valid_to,
        source_message_id,
        forgotten_at,
        created_at,
        updated_at,
        tags,
    })
}

#[tauri::command]
pub fn memory_facts_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    domain: Option<String>,
    include_forgotten: Option<bool>,
) -> Result<Vec<MemoryFactDto>, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let inc = include_forgotten.unwrap_or(false);
        let dom = domain.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let mut stmt = if inc {
            c.prepare(
                "SELECT id FROM memory_fact
                 WHERE (?1 IS NULL OR domain = ?1)
                 ORDER BY datetime(updated_at) DESC LIMIT 500",
            )
        } else {
            c.prepare(
                "SELECT id FROM memory_fact
                 WHERE (?1 IS NULL OR domain = ?1)
                   AND (forgotten_at IS NULL OR forgotten_at = '')
                 ORDER BY datetime(updated_at) DESC LIMIT 500",
            )
        }
        .map_err(|e| e.to_string())?;
        let ids = stmt
            .query_map(rusqlite::params![dom], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for id in ids {
            out.push(row_to_fact_dto(c, id)?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn memory_fact_get(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
) -> Result<MemoryFactDto, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| row_to_fact_dto(c, id))
}

#[tauri::command]
pub fn memory_fact_update(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
    summary: String,
    domain: String,
    tags: Vec<String>,
) -> Result<(), String> {
    require_unlock(&auth)?;
    let summary = summary.trim().to_string();
    if summary.is_empty() {
        return Err("Summary is empty".into());
    }
    if !valid_domain(domain.trim()) {
        return Err("Invalid domain".into());
    }
    pool.with_conn(|c| {
        let old = row_to_fact_dto(c, id)?;
        c.execute(
            "UPDATE memory_fact SET summary = ?1, domain = ?2, updated_at = datetime('now'), valid_to = NULL WHERE id = ?3",
            rusqlite::params![summary, domain.trim(), id],
        )
        .map_err(|e| e.to_string())?;
        c.execute("DELETE FROM memory_fact_tag WHERE fact_id = ?1", [id])
            .map_err(|e| e.to_string())?;
        for t in tags {
            let tid = ensure_tag(c, &t)?;
            c.execute(
                "INSERT OR IGNORE INTO memory_fact_tag (fact_id, tag_id) VALUES (?1, ?2)",
                rusqlite::params![id, tid],
            )
            .map_err(|e| e.to_string())?;
        }
        let detail = json!({ "before": old }).to_string();
        c.execute(
            "INSERT INTO memory_event (entity_type, entity_id, action, detail_json) VALUES ('memory_fact', ?1, 'updated', ?2)",
            rusqlite::params![id, detail],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

#[tauri::command]
pub fn memory_fact_forget(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        c.execute(
            "UPDATE memory_fact SET forgotten_at = datetime('now'), updated_at = datetime('now') WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO memory_event (entity_type, entity_id, action, detail_json) VALUES ('memory_fact', ?1, 'forgot', NULL)",
            [id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

fn parse_forgotten_at(s: &str) -> Option<chrono::NaiveDateTime> {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .ok()
        .or_else(|| {
            chrono::DateTime::parse_from_rfc3339(s)
                .ok()
                .map(|d| d.naive_utc())
        })
}

#[tauri::command]
pub fn memory_fact_restore(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let forgotten_at: Option<String> = c
            .query_row(
                "SELECT forgotten_at FROM memory_fact WHERE id = ?1",
                [id],
                |r| r.get::<_, Option<String>>(0),
            )
            .map_err(|_| "Fact not found".to_string())?;
        let Some(fg) = forgotten_at.filter(|x| !x.trim().is_empty()) else {
            return Err("Fact is not forgotten".into());
        };
        let Some(ft) = parse_forgotten_at(fg.trim()) else {
            return Err("Cannot parse forgotten timestamp".into());
        };
        let now = chrono::Utc::now().naive_utc();
        if now.signed_duration_since(ft).num_days() > 30 {
            return Err("Restore window expired (30 days)".into());
        }
        c.execute(
            "UPDATE memory_fact SET forgotten_at = NULL, updated_at = datetime('now') WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO memory_event (entity_type, entity_id, action, detail_json) VALUES ('memory_fact', ?1, 'restored', NULL)",
            [id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

#[tauri::command]
pub fn memory_search(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    q: Option<String>,
    tag: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<MemorySearchHitDto>, String> {
    require_unlock(&auth)?;
    let lim = limit.unwrap_or(30).clamp(1, 100);
    pool.with_conn(|c| {
        let hits = retrieval::memory_search_combined(c, q.as_deref(), tag.as_deref(), lim)
            .map_err(|e| e.to_string())?;
        Ok(hits.into_iter().map(map_ranked).collect())
    })
}

#[tauri::command]
pub fn memory_tags_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
) -> Result<Vec<MemoryTagDto>, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare("SELECT id, name FROM tag ORDER BY name LIMIT 2000")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(MemoryTagDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

fn candidate_tags_from_detail(detail_json: Option<&str>) -> Vec<String> {
    let Some(dj) = detail_json.filter(|s| !s.trim().is_empty()) else {
        return vec![];
    };
    let v: serde_json::Value = match serde_json::from_str(dj) {
        Ok(x) => x,
        Err(_) => return vec![],
    };
    v.get("tags")
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
pub fn memory_candidates_pending_for_thread(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    thread_id: i64,
) -> Result<Vec<MemoryCandidateDto>, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT c.id, c.proposed_summary, c.domain, c.source_message_id, c.status, c.created_at, c.detail_json
                 FROM memory_candidate c
                 JOIN chat_message m ON m.id = c.source_message_id
                 WHERE m.thread_id = ?1 AND c.status = 'pending'
                 ORDER BY c.id DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([thread_id], |r| {
                let detail_json: Option<String> = r.get(6)?;
                let tags = candidate_tags_from_detail(detail_json.as_deref());
                Ok(MemoryCandidateDto {
                    id: r.get(0)?,
                    proposed_summary: r.get(1)?,
                    domain: r.get(2)?,
                    source_message_id: r.get(3)?,
                    status: r.get(4)?,
                    created_at: r.get(5)?,
                    detail_json,
                    tags,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[tauri::command]
pub fn memory_candidate_reject(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
) -> Result<(), String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        c.execute(
            "UPDATE memory_candidate SET status = 'rejected' WHERE id = ?1 AND status = 'pending'",
            [id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
}

#[tauri::command]
pub fn memory_candidate_accept(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    id: i64,
    patch: MemoryAcceptPatch,
) -> Result<i64, String> {
    require_unlock(&auth)?;
    if !valid_domain(patch.domain.trim()) {
        return Err("Invalid domain".into());
    }
    let tags = patch.tags.unwrap_or_default();
    pool.with_conn(|c| {
        let (proposed, domain_col, src): (String, Option<String>, Option<i64>) = c
            .query_row(
                "SELECT proposed_summary, domain, source_message_id FROM memory_candidate WHERE id = ?1 AND status = 'pending'",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| e.to_string())?;
        let summary = patch
            .summary
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or(proposed);
        if summary.trim().is_empty() {
            return Err("Summary is empty".into());
        }
        let dom = patch.domain.trim();
        c.execute(
            "INSERT INTO memory_fact (domain, summary, source_message_id, updated_at) VALUES (?1, ?2, ?3, datetime('now'))",
            rusqlite::params![dom, summary, src],
        )
        .map_err(|e| e.to_string())?;
        let fid = c.last_insert_rowid();
        for t in &tags {
            let tid = ensure_tag(c, t)?;
            c.execute(
                "INSERT OR IGNORE INTO memory_fact_tag (fact_id, tag_id) VALUES (?1, ?2)",
                rusqlite::params![fid, tid],
            )
            .map_err(|e| e.to_string())?;
        }
        c.execute(
            "UPDATE memory_candidate SET status = 'accepted' WHERE id = ?1",
            [id],
        )
        .map_err(|e| e.to_string())?;
        let detail = json!({
            "candidateId": id,
            "suggestedDomain": domain_col,
        })
        .to_string();
        c.execute(
            "INSERT INTO memory_event (entity_type, entity_id, action, detail_json) VALUES ('memory_fact', ?1, 'created', ?2)",
            rusqlite::params![fid, detail],
        )
        .map_err(|e| e.to_string())?;
        Ok(fid)
    })
}

#[tauri::command]
pub fn memory_events_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    limit: Option<i64>,
) -> Result<Vec<MemoryEventDto>, String> {
    require_unlock(&auth)?;
    let lim = limit.unwrap_or(80).clamp(1, 500);
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT id, entity_type, entity_id, action, detail_json, created_at
                 FROM memory_event ORDER BY id DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([lim], |r| {
                Ok(MemoryEventDto {
                    id: r.get(0)?,
                    entity_type: r.get(1)?,
                    entity_id: r.get(2)?,
                    action: r.get(3)?,
                    detail_json: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[tauri::command]
pub async fn memory_suggest_from_assistant_message(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    client: State<'_, HttpClient>,
    assistant_message_id: i64,
) -> Result<u32, String> {
    require_unlock(&auth)?;
    let api_key = tokio::task::spawn_blocking(get_openrouter_key)
        .await
        .map_err(|e| e.to_string())??;
    if api_key.trim().is_empty() {
        return Err("OpenRouter API key is not set".into());
    }
    let (model_id, thread_id, asst_body) = pool.with_conn(|c| {
        let model_id = setting_get(c, "chat.selected_model_id")?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| "Select a chat model in settings".to_string())?;
        let (tid, role, st, body): (i64, String, String, String) = c
            .query_row(
                "SELECT thread_id, role, state, body FROM chat_message WHERE id = ?1",
                [assistant_message_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(|e| e.to_string())?;
        if role != "assistant" || st != "answered" {
            return Err("Not an answered assistant message — nothing to extract".into());
        }
        Ok::<_, String>((model_id, tid, body))
    })?;

    let (user_prev, ui_lang) = pool.with_conn(|c| {
        let u: Option<String> = c
            .query_row(
                "SELECT body FROM chat_message WHERE thread_id = ?1 AND role = 'user' AND id < ?2 ORDER BY id DESC LIMIT 1",
                rusqlite::params![thread_id, assistant_message_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let ui_lang: String = c
            .query_row("SELECT ui_language FROM user_profile WHERE id = 1", [], |r| r.get(0))
            .unwrap_or_else(|_| "ru".to_string());
        Ok::<_, String>((u.unwrap_or_default(), ui_lang))
    })?;

    let list = extract_candidates(
        &client.0,
        &api_key,
        &model_id,
        &user_prev,
        &asst_body,
        Some(ui_lang.as_str()),
    )
    .await?;

    let n = pool.with_conn(|c| {
        let mut inserted: u32 = 0;
        for cand in list {
            if retrieval::proposal_redundant_with_existing_facts(c, &cand.summary).map_err(|e| e.to_string())? {
                continue;
            }
            if retrieval::proposal_duplicate_pending_in_thread(c, thread_id, &cand.summary)
                .map_err(|e| e.to_string())?
            {
                continue;
            }
            let detail = json!({ "tags": cand.tags, "domain": cand.domain }).to_string();
            c.execute(
                "INSERT INTO memory_candidate (proposed_summary, domain, source_message_id, detail_json, status)
                 VALUES (?1, ?2, ?3, ?4, 'pending')",
                rusqlite::params![
                    cand.summary,
                    cand.domain.as_str(),
                    assistant_message_id,
                    detail
                ],
            )
            .map_err(|e| e.to_string())?;
            inserted += 1;
        }
        Ok::<_, String>(inserted)
    })?;
    Ok(n)
}

// --- Verbatim palace (wings / rooms / drawers) ---

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PalaceWingDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub sort_order: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PalaceRoomDto {
    pub id: i64,
    pub wing_id: i64,
    pub thread_id: Option<i64>,
    pub name: String,
    pub sort_order: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PalaceDrawerDto {
    pub id: i64,
    pub room_id: i64,
    pub source_type: String,
    pub thread_id: Option<i64>,
    pub wing_name: String,
    pub room_name: String,
    pub body: String,
    pub created_at: String,
}

#[tauri::command]
pub fn palace_wings_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
) -> Result<Vec<PalaceWingDto>, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare("SELECT id, name, slug, sort_order FROM memory_wing ORDER BY sort_order ASC, id ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PalaceWingDto {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    slug: r.get(2)?,
                    sort_order: r.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[tauri::command]
pub fn palace_rooms_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    wing_id: i64,
) -> Result<Vec<PalaceRoomDto>, String> {
    require_unlock(&auth)?;
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT id, wing_id, thread_id, name, sort_order FROM memory_room WHERE wing_id = ?1 ORDER BY sort_order ASC, id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([wing_id], |r| {
                Ok(PalaceRoomDto {
                    id: r.get(0)?,
                    wing_id: r.get(1)?,
                    thread_id: r.get(2)?,
                    name: r.get(3)?,
                    sort_order: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[tauri::command]
pub fn palace_drawers_list(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    room_id: i64,
    limit: Option<i64>,
) -> Result<Vec<PalaceDrawerDto>, String> {
    require_unlock(&auth)?;
    let lim = limit.unwrap_or(80).clamp(1, 500);
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT d.id, d.room_id, d.source_type, d.thread_id, d.body, d.created_at, w.name, r.name
                 FROM memory_drawer d
                 JOIN memory_room r ON r.id = d.room_id
                 JOIN memory_wing w ON w.id = r.wing_id
                 WHERE d.room_id = ?1
                 ORDER BY d.id DESC
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params![room_id, lim], |r| {
                Ok(PalaceDrawerDto {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    source_type: r.get(2)?,
                    thread_id: r.get(3)?,
                    body: r.get(4)?,
                    created_at: r.get(5)?,
                    wing_name: r.get(6)?,
                    room_name: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

/// Recent drawers across all wings/rooms (newest first). For Palace default / overview.
#[tauri::command]
pub fn palace_drawers_recent(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    limit: Option<i64>,
) -> Result<Vec<PalaceDrawerDto>, String> {
    require_unlock(&auth)?;
    let lim = limit.unwrap_or(80).clamp(1, 500);
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT d.id, d.room_id, d.source_type, d.thread_id, d.body, d.created_at, w.name, r.name
                 FROM memory_drawer d
                 JOIN memory_room r ON r.id = d.room_id
                 JOIN memory_wing w ON w.id = r.wing_id
                 ORDER BY d.id DESC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([lim], |r| {
                Ok(PalaceDrawerDto {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    source_type: r.get(2)?,
                    thread_id: r.get(3)?,
                    body: r.get(4)?,
                    created_at: r.get(5)?,
                    wing_name: r.get(6)?,
                    room_name: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[tauri::command]
pub fn palace_drawers_search(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    q: String,
    limit: Option<i64>,
) -> Result<Vec<PalaceDrawerDto>, String> {
    require_unlock(&auth)?;
    let lim = limit.unwrap_or(40).clamp(1, 200);
    let Some(expr) = retrieval::fts_match_query(q.trim()) else {
        return Ok(vec![]);
    };
    pool.with_conn(|c| {
        let mut stmt = c
            .prepare(
                "SELECT d.id, d.room_id, d.source_type, d.thread_id, d.body, d.created_at, w.name, r.name
                 FROM memory_drawer_fts AS f
                 JOIN memory_drawer AS d ON d.id = f.rowid
                 JOIN memory_room r ON r.id = d.room_id
                 JOIN memory_wing w ON w.id = r.wing_id
                 WHERE f MATCH ?1
                 ORDER BY rank
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params![expr, lim], |r| {
                Ok(PalaceDrawerDto {
                    id: r.get(0)?,
                    room_id: r.get(1)?,
                    source_type: r.get(2)?,
                    thread_id: r.get(3)?,
                    body: r.get(4)?,
                    created_at: r.get(5)?,
                    wing_name: r.get(6)?,
                    room_name: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(rows)
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PalaceDrawerIngestFileReq {
    pub wing_id: i64,
    pub room_id: i64,
    pub path: String,
}

fn validate_palace_label(raw: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Name is empty".into());
    }
    if t.chars().count() > 120 {
        return Err("Name too long (max 120 characters)".into());
    }
    if t.chars().any(|c| c.is_control()) {
        return Err("Name cannot contain control characters".into());
    }
    Ok(t.to_string())
}

fn slugify_wing(raw: &str) -> String {
    let mut s: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.trim_matches('-').to_string()
}

#[tauri::command]
pub fn palace_wing_create(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    name: String,
) -> Result<i64, String> {
    require_unlock(&auth)?;
    let name = validate_palace_label(&name)?;
    let mut base = slugify_wing(&name);
    if base.is_empty() {
        base = "wing".into();
    }
    pool.with_conn(|c| {
        let mut slug = base.clone();
        let mut n = 0i64;
        loop {
            let exists: i32 = c
                .query_row("SELECT COUNT(*) FROM memory_wing WHERE slug = ?1", [&slug], |r| r.get(0))
                .map_err(|e| e.to_string())?;
            if exists == 0 {
                break;
            }
            n += 1;
            slug = format!("{base}-{n}");
        }
        let max_so: i64 = c
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM memory_wing",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO memory_wing (name, slug, sort_order) VALUES (?1, ?2, ?3)",
            rusqlite::params![name, slug, max_so + 1],
        )
        .map_err(|e| e.to_string())?;
        Ok::<i64, String>(c.last_insert_rowid())
    })
}

#[tauri::command]
pub fn palace_room_create(
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    wing_id: i64,
    name: String,
) -> Result<i64, String> {
    require_unlock(&auth)?;
    let name = validate_palace_label(&name)?;
    pool.with_conn(|c| {
        let exists: i32 = c
            .query_row("SELECT COUNT(*) FROM memory_wing WHERE id = ?1", [wing_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            return Err("Wing not found".into());
        }
        let max_so: i64 = c
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) FROM memory_room WHERE wing_id = ?1",
                [wing_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO memory_room (wing_id, thread_id, name, sort_order) VALUES (?1, NULL, ?2, ?3)",
            rusqlite::params![wing_id, name, max_so + 1],
        )
        .map_err(|e| e.to_string())?;
        Ok::<i64, String>(c.last_insert_rowid())
    })
}

#[tauri::command]
pub async fn palace_ingest_file(
    app: AppHandle,
    pool: State<'_, DbPool>,
    auth: State<'_, AuthState>,
    client: State<'_, HttpClient>,
    req: PalaceDrawerIngestFileReq,
) -> Result<i64, String> {
    require_unlock(&auth)?;
    let text = tokio::task::spawn_blocking({
        let path = req.path.clone();
        move || std::fs::read_to_string(&path)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("File is empty".into());
    }
    let body = trimmed.chars().take(120_000).collect::<String>();
    let drawer_id = pool.with_conn(|c| {
        let n: i32 = c
            .query_row(
                "SELECT COUNT(*) FROM memory_room WHERE id = ?1 AND wing_id = ?2",
                rusqlite::params![req.room_id, req.wing_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("Room not found for this wing".into());
        }
        let fname = std::path::Path::new(&req.path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        let meta = json!({ "path": req.path, "fileName": fname }).to_string();
        c.execute(
            "INSERT INTO memory_drawer (room_id, source_type, body, meta_json, updated_at)
             VALUES (?1, 'file', ?2, ?3, datetime('now'))",
            rusqlite::params![req.room_id, body, meta],
        )
        .map_err(|e| e.to_string())?;
        Ok::<i64, String>(c.last_insert_rowid())
    })?;
    palace::spawn_drawer_embedding_index(app, client.0.clone(), drawer_id);
    Ok(drawer_id)
}
