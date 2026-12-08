CREATE TABLE IF NOT EXISTS asset_checks (
    user_id       TEXT NOT NULL,
    asset_id      TEXT NOT NULL,
    owned         INTEGER NOT NULL DEFAULT 0,
    checksum      TEXT,
    missing_since TEXT,
    checked_at    TEXT NOT NULL,
    PRIMARY KEY (user_id, asset_id)
);
