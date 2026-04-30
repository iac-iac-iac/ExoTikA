-- Phase 4: soft forget, candidate metadata, FTS5 index for memory search
PRAGMA foreign_keys = ON;

-- Remembered facts can be soft-forgotten (still in DB for timeline / restore window)
ALTER TABLE memory_fact ADD COLUMN forgotten_at TEXT;

-- Optional JSON: {"tags":["a"],"domain":"..."} for UI previews / extractor
ALTER TABLE memory_candidate ADD COLUMN detail_json TEXT;

-- Standalone FTS5 (rowid = memory_fact.id); kept in sync via triggers
CREATE VIRTUAL TABLE IF NOT EXISTS memory_fact_fts USING fts5(
  summary,
  tokenize = 'unicode61'
);

CREATE TRIGGER IF NOT EXISTS memory_fact_ai AFTER INSERT ON memory_fact
WHEN new.forgotten_at IS NULL
BEGIN
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

CREATE TRIGGER IF NOT EXISTS memory_fact_ad AFTER DELETE ON memory_fact BEGIN
  INSERT INTO memory_fact_fts(memory_fact_fts, rowid, summary) VALUES ('delete', old.id, old.summary);
END;

CREATE TRIGGER IF NOT EXISTS memory_fact_au_summary AFTER UPDATE OF summary ON memory_fact
WHEN new.forgotten_at IS NULL
BEGIN
  INSERT INTO memory_fact_fts(memory_fact_fts, rowid, summary) VALUES ('delete', old.id, old.summary);
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

CREATE TRIGGER IF NOT EXISTS memory_fact_au_forget AFTER UPDATE OF forgotten_at ON memory_fact
WHEN new.forgotten_at IS NOT NULL AND (old.forgotten_at IS NULL OR old.forgotten_at = '')
BEGIN
  INSERT INTO memory_fact_fts(memory_fact_fts, rowid, summary) VALUES ('delete', old.id, old.summary);
END;

CREATE TRIGGER IF NOT EXISTS memory_fact_au_restore AFTER UPDATE OF forgotten_at ON memory_fact
WHEN new.forgotten_at IS NULL AND old.forgotten_at IS NOT NULL AND old.forgotten_at != ''
BEGIN
  INSERT INTO memory_fact_fts(rowid, summary) VALUES (new.id, new.summary);
END;

INSERT INTO memory_fact_fts(rowid, summary)
SELECT id, summary FROM memory_fact WHERE forgotten_at IS NULL;
