-- Phase 3: richer message lifecycle for queue / errors
PRAGMA foreign_keys = OFF;

BEGIN TRANSACTION;

UPDATE memory_fact SET source_message_id = NULL WHERE source_message_id IS NOT NULL;
UPDATE memory_candidate SET source_message_id = NULL WHERE source_message_id IS NOT NULL;

CREATE TABLE chat_message_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  thread_id INTEGER NOT NULL REFERENCES chat_thread(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
  body TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'draft' CHECK (state IN ('draft', 'queued', 'sent', 'answered', 'error')),
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  meta_json TEXT
);

INSERT INTO chat_message_new (id, thread_id, role, body, state, created_at, meta_json)
SELECT id, thread_id, role, body, state, created_at, meta_json FROM chat_message;

DROP TABLE chat_message;
ALTER TABLE chat_message_new RENAME TO chat_message;

CREATE INDEX IF NOT EXISTS idx_chat_message_thread ON chat_message(thread_id);

COMMIT;

PRAGMA foreign_keys = ON;
