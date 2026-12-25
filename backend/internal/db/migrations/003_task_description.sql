-- Add optional task description column (idempotent for existing databases).
ALTER TABLE tasks
    ADD COLUMN IF NOT EXISTS description TEXT NOT NULL DEFAULT '';
