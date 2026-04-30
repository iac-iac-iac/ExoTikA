-- Expand memory_fact.domain enum + rebuild FTS (triggers recreated).
PRAGMA foreign_keys = OFF;

BEGIN;

CREATE TABLE _memory_fact_tag_backup AS SELECT * FROM memory_fact_tag;

DROP TABLE memory_fact_tag;

CREATE TABLE memory_fact_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  domain TEXT NOT NULL CHECK (domain IN (
    'emotions_psyche',
    'health_body',
    'relations_social',
    'work_study',
    'values_goals_meaning',
    'triggers_stress_coping',
    'life_routine_misc',
    'other',
    'hobbies_sports',
    'finance_money',
    'education_learning',
    'home_housing'
  )),
  summary TEXT NOT NULL,
  valid_from TEXT,
  valid_to TEXT,
  source_message_id INTEGER REFERENCES chat_message(id) ON DELETE SET NULL,
  confidence REAL,
  embedding BLOB,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now')),
  forgotten_at TEXT
);

INSERT INTO memory_fact_new (
  id, domain, summary, valid_from, valid_to, source_message_id, confidence, embedding, created_at, updated_at, forgotten_at
)
SELECT id, domain, summary, valid_from, valid_to, source_message_id, confidence, embedding, created_at, updated_at, forgotten_at
FROM memory_fact;

DROP TABLE memory_fact;

ALTER TABLE memory_fact_new RENAME TO memory_fact;

CREATE TABLE memory_fact_tag (
  fact_id INTEGER NOT NULL REFERENCES memory_fact(id) ON DELETE CASCADE,
  tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  PRIMARY KEY (fact_id, tag_id)
);

INSERT INTO memory_fact_tag SELECT * FROM _memory_fact_tag_backup;

DROP TABLE _memory_fact_tag_backup;

CREATE INDEX IF NOT EXISTS idx_memory_fact_domain ON memory_fact(domain);

DROP TABLE IF EXISTS memory_fact_fts;

CREATE VIRTUAL TABLE memory_fact_fts USING fts5(
  summary,
  tokenize = 'unicode61'
);

CREATE TRIGGER memory_fact_ai AFTER INSERT ON memory_fact
WHEN new.forgotten_at IS NULL OR new.forgotten_at = ''
BEGIN
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

CREATE TRIGGER memory_fact_ad AFTER DELETE ON memory_fact BEGIN
  DELETE FROM memory_fact_fts WHERE rowid = old.id;
END;

CREATE TRIGGER memory_fact_au_summary AFTER UPDATE OF summary ON memory_fact
WHEN new.forgotten_at IS NULL OR new.forgotten_at = ''
BEGIN
  DELETE FROM memory_fact_fts WHERE rowid = old.id;
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

CREATE TRIGGER memory_fact_au_forget AFTER UPDATE OF forgotten_at ON memory_fact
WHEN new.forgotten_at IS NOT NULL AND new.forgotten_at != '' AND (old.forgotten_at IS NULL OR old.forgotten_at = '')
BEGIN
  DELETE FROM memory_fact_fts WHERE rowid = old.id;
END;

CREATE TRIGGER memory_fact_au_restore AFTER UPDATE OF forgotten_at ON memory_fact
WHEN (new.forgotten_at IS NULL OR new.forgotten_at = '') AND old.forgotten_at IS NOT NULL AND old.forgotten_at != ''
BEGIN
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

INSERT INTO memory_fact_fts(rowid, summary)
SELECT id, summary FROM memory_fact WHERE forgotten_at IS NULL OR forgotten_at = '';

COMMIT;

PRAGMA foreign_keys = ON;
