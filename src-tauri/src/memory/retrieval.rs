use rusqlite::{Connection, Result as SqlResult};
use std::collections::HashSet;

pub const DOMAINS: [&str; 12] = [
    "emotions_psyche",
    "health_body",
    "relations_social",
    "work_study",
    "values_goals_meaning",
    "triggers_stress_coping",
    "life_routine_misc",
    "other",
    "hobbies_sports",
    "finance_money",
    "education_learning",
    "home_housing",
];

pub fn valid_domain(d: &str) -> bool {
    DOMAINS.iter().any(|x| *x == d)
}

/// Build FTS5 MATCH expression: OR of alphanumeric-ish tokens.
pub fn fts_match_query(raw: &str) -> Option<String> {
    let parts: Vec<String> = raw
        .split_whitespace()
        .filter(|w| w.chars().count() >= 2)
        .filter_map(|w| {
            let s: String = w
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '\''))
                .collect();
            if s.len() >= 2 {
                Some(s)
            } else {
                None
            }
        })
        .take(8)
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(parts.join(" OR "))
}

#[derive(Debug, Clone)]
pub struct RankedFact {
    pub id: i64,
    pub domain: String,
    pub summary: String,
}

pub fn recent_facts(conn: &Connection, limit: i64) -> SqlResult<Vec<RankedFact>> {
    let mut stmt = conn.prepare(
        "SELECT id, domain, summary FROM memory_fact
         WHERE forgotten_at IS NULL OR forgotten_at = ''
         ORDER BY datetime(updated_at) DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([limit], |r| {
            Ok(RankedFact {
                id: r.get(0)?,
                domain: r.get(1)?,
                summary: r.get(2)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;
    Ok(rows)
}

pub fn search_by_tag(conn: &Connection, tag: &str, limit: i64) -> SqlResult<Vec<RankedFact>> {
    let mut stmt = conn.prepare(
        "SELECT mf.id, mf.domain, mf.summary
         FROM memory_fact mf
         JOIN memory_fact_tag mft ON mft.fact_id = mf.id
         JOIN tag t ON t.id = mft.tag_id
         WHERE t.name = ?1 COLLATE NOCASE
           AND (mf.forgotten_at IS NULL OR mf.forgotten_at = '')
         ORDER BY datetime(mf.updated_at) DESC
         LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![tag.trim(), limit], |r| {
            Ok(RankedFact {
                id: r.get(0)?,
                domain: r.get(1)?,
                summary: r.get(2)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;
    Ok(rows)
}

/// Text (FTS), tag filter, or recent facts when both inputs are empty.
pub fn memory_search_combined(
    conn: &Connection,
    q: Option<&str>,
    tag: Option<&str>,
    limit: i64,
) -> SqlResult<Vec<RankedFact>> {
    let ql = q.map(str::trim).filter(|s| !s.is_empty());
    let tl = tag.map(str::trim).filter(|s| !s.is_empty());
    match (ql, tl) {
        (Some(qs), None) => search_facts(conn, qs, limit),
        (None, Some(ts)) => search_by_tag(conn, ts, limit),
        (Some(qs), Some(ts)) => {
            use std::collections::HashSet;
            let cap = (limit * 3).max(12);
            let fts = search_facts(conn, qs, cap)?;
            let tagged = search_by_tag(conn, ts, cap)?;
            let tag_ids: HashSet<i64> = tagged.iter().map(|h| h.id).collect();
            let mut out: Vec<RankedFact> = fts.into_iter().filter(|h| tag_ids.contains(&h.id)).collect();
            out.truncate(limit as usize);
            Ok(out)
        }
        (None, None) => recent_facts(conn, limit),
    }
}

pub fn search_facts(conn: &Connection, q: &str, limit: i64) -> SqlResult<Vec<RankedFact>> {
    let Some(expr) = fts_match_query(q) else {
        return Ok(vec![]);
    };
    let mut stmt = conn.prepare(
        "SELECT mf.id, mf.domain, mf.summary
         FROM memory_fact_fts AS f
         JOIN memory_fact AS mf ON mf.id = f.rowid
         WHERE f MATCH ?1
           AND (mf.forgotten_at IS NULL OR mf.forgotten_at = '')
         ORDER BY rank
         LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(rusqlite::params![expr, limit], |r| {
            Ok(RankedFact {
                id: r.get(0)?,
                domain: r.get(1)?,
                summary: r.get(2)?,
            })
        })?
        .collect::<SqlResult<Vec<_>>>()?;
    Ok(rows)
}

pub fn latest_fact_summary(conn: &Connection) -> SqlResult<Option<String>> {
    let mut stmt = conn.prepare(
        "SELECT summary FROM memory_fact
         WHERE forgotten_at IS NULL OR forgotten_at = ''
         ORDER BY datetime(updated_at) DESC LIMIT 1",
    )?;
    let mut rows = stmt.query([])?;
    if let Some(row) = rows.next()? {
        Ok(Some(row.get(0)?))
    } else {
        Ok(None)
    }
}

/// Merge FTS-ranked facts with recently updated rows so **new chat threads** still get profile
/// context when the current message doesn't match stored wording (e.g. «как меня зовут» vs «Иван»).
fn facts_for_chat_turn(conn: &Connection, user_turn: &str, cap: usize) -> SqlResult<Vec<RankedFact>> {
    let mut seen: HashSet<i64> = HashSet::new();
    let mut merged: Vec<RankedFact> = Vec::new();

    for h in search_facts(conn, user_turn, cap as i64)? {
        if merged.len() >= cap {
            break;
        }
        if seen.insert(h.id) {
            merged.push(h);
        }
    }

    if merged.len() < cap {
        let fetch = ((cap - merged.len()) as i64 * 3).max(12);
        let recent = recent_facts(conn, fetch)?;
        for h in recent {
            if merged.len() >= cap {
                break;
            }
            if seen.insert(h.id) {
                merged.push(h);
            }
        }
    }

    if merged.is_empty() {
        if let Some(s) = latest_fact_summary(conn)? {
            merged.push(RankedFact {
                id: 0,
                domain: "other".into(),
                summary: s,
            });
        }
    }

    Ok(merged)
}

/// Normalize summary for deduplication (trim, collapse whitespace, lowercase).
pub fn normalize_fact_summary_key(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn is_stop_token(w: &str) -> bool {
    const STOP: &[&str] = &[
        "и", "в", "во", "не", "что", "он", "на", "я", "с", "со", "как", "а", "то", "все",
        "она", "так", "его", "но", "да", "ты", "к", "у", "же", "вы", "за", "бы", "по", "ли",
        "из", "от", "до", "мы", "это", "для", "при", "или", "the", "a", "an", "is", "are",
        "was", "to", "of", "in", "and", "that", "it", "at", "on",
        "пользователь", "использует", "используете", "работаете", "работает", "пишет",
        "также", "ещё", "еще", "код", "кода", "написания",
    ];
    STOP.iter().any(|&s| s == w)
}

/// Alphanumeric-ish tokens (punctuation glues e.g. next.js → nextjs).
fn content_tokens(raw: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut cur = String::new();
    for ch in raw.to_lowercase().chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            cur.push(ch);
        } else {
            if cur.chars().count() >= 3 && !is_stop_token(cur.as_str()) {
                out.insert(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
        }
    }
    if cur.chars().count() >= 3 && !is_stop_token(cur.as_str()) {
        out.insert(cur);
    }
    out
}

/// Coverage of proposed tokens inside existing text (substring or short prefix for RU inflection).
fn proposed_tokens_covered_by_existing(proposed_tokens: &HashSet<String>, existing_lower: &str) -> (usize, usize) {
    let mut hit = 0usize;
    for w in proposed_tokens {
        if existing_lower.contains(w.as_str()) {
            hit += 1;
            continue;
        }
        let wc = w.chars().count();
        if wc >= 5 {
            let take = wc.min(8).max(5);
            let pref: String = w.chars().take(take).collect();
            if existing_lower.contains(pref.as_str()) {
                hit += 1;
            }
        }
    }
    (hit, proposed_tokens.len())
}

fn paraphrase_redundant(proposed: &str, existing: &str) -> bool {
    let prop_words = content_tokens(proposed);
    if prop_words.len() < 4 {
        return false;
    }
    let el = existing.to_lowercase();
    let (hit, n) = proposed_tokens_covered_by_existing(&prop_words, &el);
    if n == 0 {
        return false;
    }
    let cov = hit as f32 / n as f32;
    cov >= 0.45 || (hit >= 4 && cov >= 0.34) || (hit >= 5 && cov >= 0.30)
}

/// True if a **non-forgotten** fact already matches this proposal (exact normalized, substring, or paraphrase).
pub fn proposal_redundant_with_existing_facts(conn: &Connection, proposed: &str) -> SqlResult<bool> {
    let key = normalize_fact_summary_key(proposed);
    if key.len() < 12 {
        return Ok(false);
    }
    let mut stmt = conn.prepare(
        "SELECT summary FROM memory_fact WHERE forgotten_at IS NULL OR forgotten_at = ''",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    for row in rows {
        let existing = row?;
        let ek = normalize_fact_summary_key(&existing);
        if ek == key {
            return Ok(true);
        }
        let (short, long) = if key.len() <= ek.len() {
            (key.as_str(), ek.as_str())
        } else {
            (ek.as_str(), key.as_str())
        };
        if short.len() >= 32 && long.contains(short) {
            return Ok(true);
        }
        if paraphrase_redundant(&key, &ek) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// True if the same normalized summary is already a pending candidate in this thread.
pub fn proposal_duplicate_pending_in_thread(
    conn: &Connection,
    thread_id: i64,
    proposed: &str,
) -> SqlResult<bool> {
    let key = normalize_fact_summary_key(proposed);
    if key.len() < 8 {
        return Ok(false);
    }
    let mut stmt = conn.prepare(
        "SELECT c.proposed_summary FROM memory_candidate c
         INNER JOIN chat_message m ON m.id = c.source_message_id
         WHERE c.status = 'pending' AND m.thread_id = ?1",
    )?;
    let rows = stmt.query_map([thread_id], |r| r.get::<_, String>(0))?;
    for row in rows {
        let s = row?;
        let sk = normalize_fact_summary_key(&s);
        if sk == key {
            return Ok(true);
        }
        let (short, long) = if key.len() <= sk.len() {
            (key.as_str(), sk.as_str())
        } else {
            (sk.as_str(), key.as_str())
        };
        if short.len() >= 28 && long.contains(short) {
            return Ok(true);
        }
        if paraphrase_redundant(&key, &sk) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Short line for UI microfact banner: top merged hit (FTS-first, then recency).
pub fn microfact_for_user(conn: &Connection, user_turn: &str) -> Option<String> {
    facts_for_chat_turn(conn, user_turn, 5)
        .ok()
        .and_then(|v| v.first().map(|h| clamp_line(&h.summary, 220)))
}

fn clamp_line(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let end = t.char_indices().nth(max).map(|(i, _)| i).unwrap_or(t.len());
        format!("{}…", t.get(..end).unwrap_or(t).trim_end())
    }
}

/// Bullet list for system prompt (bounded size).
pub fn memory_context_block(conn: &Connection, user_turn: &str, cap_lines: usize, max_chars: usize) -> String {
    let Ok(hits) = facts_for_chat_turn(conn, user_turn, cap_lines) else {
        return String::new();
    };
    let mut out = String::new();
    for h in hits.into_iter().take(cap_lines) {
        let line = format!(
            "- [{}] {}\n",
            h.domain,
            h.summary.replace('\n', " ").trim()
        );
        if out.len() + line.len() > max_chars {
            break;
        }
        out.push_str(&line);
    }
    out.trim_end().to_string()
}
