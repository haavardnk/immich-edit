CREATE TABLE IF NOT EXISTS model_files (
    model_id      TEXT NOT NULL REFERENCES models(id),
    position      INTEGER NOT NULL,
    content_hash  TEXT NOT NULL,
    PRIMARY KEY (model_id, position)
);

INSERT INTO model_files (model_id, position, content_hash)
    SELECT id, 1, aux_hash FROM models WHERE aux_hash IS NOT NULL;

ALTER TABLE models DROP COLUMN aux_hash;
