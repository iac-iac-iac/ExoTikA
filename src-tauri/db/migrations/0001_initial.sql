-- ExoTikA MVP schema (phase 2). domain keys match R3-7 (internal locale-independent enum).
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS user_profile (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  display_name TEXT,
  ui_language TEXT NOT NULL DEFAULT 'ru',
  tone_preset TEXT,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_thread (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  title TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS chat_message (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  thread_id INTEGER NOT NULL REFERENCES chat_thread(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
  body TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'sent', 'answered')),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  meta_json TEXT
);

CREATE INDEX IF NOT EXISTS idx_chat_message_thread ON chat_message(thread_id);

CREATE TABLE IF NOT EXISTS raw_note (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  body TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS tag (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS memory_fact (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  domain TEXT NOT NULL CHECK (domain IN (
    'emotions_psyche',
    'health_body',
    'relations_social',
    'work_study',
    'values_goals_meaning',
    'triggers_stress_coping',
    'life_routine_misc',
    'other'
  )),
  summary TEXT NOT NULL,
  valid_from TEXT,
  valid_to TEXT,
  source_message_id INTEGER REFERENCES chat_message(id) ON DELETE SET NULL,
  confidence REAL,
  embedding BLOB,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS memory_fact_tag (
  fact_id INTEGER NOT NULL REFERENCES memory_fact(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  PRIMARY KEY (fact_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_memory_fact_domain ON memory_fact(domain);

CREATE TABLE IF NOT EXISTS memory_candidate (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  proposed_summary TEXT NOT NULL,
  domain TEXT,
  source_message_id INTEGER REFERENCES chat_message(id) ON DELETE SET NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'rejected', 'expired')),
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS memory_event (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  entity_type TEXT NOT NULL,
  entity_id INTEGER NOT NULL,
  action TEXT NOT NULL,
  detail_json TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_memory_event_entity ON memory_event(entity_type, entity_id);

CREATE TABLE IF NOT EXISTS usage_ledger (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  model_id TEXT,
  prompt_tokens INTEGER,
  completion_tokens INTEGER,
  cost_usd_cents INTEGER,
  recorded_at TEXT NOT NULL DEFAULT (datetime('now')),
  meta_json TEXT
);

CREATE TABLE IF NOT EXISTS app_log_meta (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  logs_enabled INTEGER NOT NULL DEFAULT 1,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

INSERT OR IGNORE INTO user_profile (id, ui_language) VALUES (1, 'ru');
INSERT OR IGNORE INTO app_log_meta (id, logs_enabled) VALUES (1, 1);
