ALTER TABLE import_files ADD COLUMN target TEXT;

ALTER TABLE imports ADD COLUMN scanned INTEGER NOT NULL DEFAULT 0;

CREATE TABLE import_folders (
    import_id TEXT PRIMARY KEY NOT NULL,
    path TEXT NOT NULL
);
