CREATE INDEX import_files_by_asset ON import_files (asset_id) WHERE asset_id IS NOT NULL;
