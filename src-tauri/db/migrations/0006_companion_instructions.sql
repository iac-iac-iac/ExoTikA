-- Phase 5: optional short user hints for style (validated); not a full system prompt (phase 11).
PRAGMA foreign_keys = ON;

ALTER TABLE user_profile ADD COLUMN companion_instructions TEXT;
