CREATE TABLE external_libraries (
    id TEXT PRIMARY KEY NOT NULL,
    owner_id TEXT NOT NULL,
    owner_name TEXT NOT NULL,
    name TEXT NOT NULL,
    paths_json TEXT NOT NULL,
    exclusions_json TEXT NOT NULL,
    samples_json TEXT,
    confirmed INTEGER NOT NULL DEFAULT 0
);
