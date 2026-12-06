UPDATE export_presets
SET name = substr(name, 1, 69) || ' (' || substr(id, 1, 8) || ')'
WHERE EXISTS (
    SELECT 1 FROM export_presets AS older
    WHERE older.user_id = export_presets.user_id
      AND older.name = export_presets.name COLLATE NOCASE
      AND (
          older.created_at < export_presets.created_at
          OR (older.created_at = export_presets.created_at AND older.id < export_presets.id)
      )
);

DROP INDEX IF EXISTS idx_export_presets_owner;

CREATE UNIQUE INDEX IF NOT EXISTS idx_export_presets_name
    ON export_presets (user_id, name COLLATE NOCASE);
