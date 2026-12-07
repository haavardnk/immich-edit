ALTER TABLE export_presets ADD COLUMN is_default INTEGER NOT NULL DEFAULT 0;

CREATE UNIQUE INDEX IF NOT EXISTS idx_export_presets_default
    ON export_presets (user_id) WHERE is_default = 1;
