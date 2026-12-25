CREATE TABLE imports (
    id TEXT PRIMARY KEY NOT NULL,
    user_id TEXT NOT NULL,
    finished_at TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX imports_by_user ON imports (user_id, created_at);

CREATE TABLE import_files (
    import_id TEXT NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified_at TEXT,
    captured_at TEXT,
    received INTEGER NOT NULL DEFAULT 0,
    sha1 TEXT,
    state TEXT NOT NULL DEFAULT 'receiving',
    updated_at TEXT NOT NULL,
    PRIMARY KEY (import_id, position)
);

CREATE INDEX import_files_by_state ON import_files (state, updated_at);
