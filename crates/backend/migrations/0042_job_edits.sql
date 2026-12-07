CREATE TABLE IF NOT EXISTS job_edits (
    job_id      TEXT NOT NULL,
    asset_id    TEXT NOT NULL,
    edits_json  TEXT NOT NULL,
    PRIMARY KEY (job_id, asset_id),
    FOREIGN KEY (job_id) REFERENCES jobs(id) ON DELETE CASCADE
);

INSERT INTO job_edits (job_id, asset_id, edits_json)
SELECT DISTINCT ji.job_id, ji.asset_id, e.edits_json
FROM job_items ji
JOIN jobs j ON j.id = ji.job_id
JOIN edits e ON e.user_id = j.user_id AND e.asset_id = ji.asset_id
WHERE j.kind IN ('export_immich', 'download_zip');
