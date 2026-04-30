-- FTS5 standalone tables: remove rows with DELETE, not INSERT ... VALUES('delete', ...) —
-- the latter works only for contentless / external-content FTS5 (see sqlite.org/fts5.html §6.3).
PRAGMA foreign_keys = ON;

DROP TRIGGER IF EXISTS memory_fact_ad;
DROP TRIGGER IF EXISTS memory_fact_au_summary;
DROP TRIGGER IF EXISTS memory_fact_au_forget;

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
