-- Assistant display name (UI only; does not change model system prompt).
PRAGMA foreign_keys = ON;

ALTER TABLE user_profile ADD COLUMN assistant_display_name TEXT;
