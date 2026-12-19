CREATE TABLE IF NOT EXISTS hdr_probes (
    user_id   TEXT NOT NULL,
    asset_id  TEXT NOT NULL,
    kind      TEXT,
    probed_at TEXT NOT NULL,
    PRIMARY KEY (user_id, asset_id)
);

CREATE TABLE IF NOT EXISTS hdr_scans (
    user_id       TEXT PRIMARY KEY,
    created_after TEXT NOT NULL
);
