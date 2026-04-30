-- Verbatim "palace" hierarchy (wings → rooms → drawers) + FTS + optional embeddings (semantics).
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS memory_wing (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL,
  slug TEXT NOT NULL UNIQUE,
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS memory_room (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  wing_id INTEGER NOT NULL REFERENCES memory_wing(id) ON DELETE CASCADE,
  thread_id INTEGER UNIQUE REFERENCES chat_thread(id) ON DELETE SET NULL,
  name TEXT NOT NULL,
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_memory_room_wing ON memory_room(wing_id);
CREATE INDEX IF NOT EXISTS idx_memory_room_thread ON memory_room(thread_id);

CREATE TABLE IF NOT EXISTS memory_drawer (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  room_id INTEGER NOT NULL REFERENCES memory_room(id) ON DELETE CASCADE,
  source_type TEXT NOT NULL CHECK (source_type IN ('chat_turn', 'file', 'note')),
  thread_id INTEGER REFERENCES chat_thread(id) ON DELETE SET NULL,
  user_message_id INTEGER REFERENCES chat_message(id) ON DELETE SET NULL,
  assistant_message_id INTEGER REFERENCES chat_message(id) ON DELETE SET NULL,
  body TEXT NOT NULL,
  meta_json TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_memory_drawer_room ON memory_drawer(room_id);
CREATE INDEX IF NOT EXISTS idx_memory_drawer_thread ON memory_drawer(thread_id);

CREATE VIRTUAL TABLE IF NOT EXISTS memory_drawer_fts USING fts5(
  body,
  tokenize = 'unicode61'
);

CREATE TRIGGER IF NOT EXISTS memory_drawer_ai AFTER INSERT ON memory_drawer BEGIN
  INSERT INTO memory_drawer_fts(rowid, body) VALUES (new.id, new.body);
END;

CREATE TRIGGER IF NOT EXISTS memory_drawer_ad AFTER DELETE ON memory_drawer BEGIN
  DELETE FROM memory_drawer_fts WHERE rowid = old.id;
END;

CREATE TRIGGER IF NOT EXISTS memory_drawer_au_body AFTER UPDATE OF body ON memory_drawer BEGIN
  DELETE FROM memory_drawer_fts WHERE rowid = old.id;
  INSERT INTO memory_drawer_fts(rowid, body) VALUES (new.id, new.body);
END;

CREATE TABLE IF NOT EXISTS memory_drawer_embedding (
  drawer_id INTEGER PRIMARY KEY REFERENCES memory_drawer(id) ON DELETE CASCADE,
  model_id TEXT NOT NULL,
  dim INTEGER NOT NULL,
  vector BLOB NOT NULL
);

INSERT OR IGNORE INTO memory_wing (id, name, slug, sort_order) VALUES (1, 'General', 'general', 0);
INSERT OR IGNORE INTO memory_room (id, wing_id, thread_id, name, sort_order)
VALUES (1, 1, NULL, 'Inbox', 0);
