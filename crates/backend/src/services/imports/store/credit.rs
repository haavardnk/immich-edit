use raw_pipeline::metadata::Credit;
use uuid::Uuid;

use super::{ImportStore, ImportStoreError};
use crate::services::imports::ImportOptions;

impl ImportStore {
    pub async fn credit(&self, owner: Uuid, asset: Uuid) -> Result<Credit, ImportStoreError> {
        let options = sqlx::query_scalar::<_, String>(
            "SELECT i.options_json FROM import_files f JOIN imports i ON i.id = f.import_id \
             WHERE f.asset_id = ?1 AND f.added = 1 AND i.user_id = ?2 \
             ORDER BY i.created_at DESC LIMIT 1",
        )
        .bind(asset.to_string())
        .bind(owner.to_string())
        .fetch_optional(&self.pool)
        .await?;
        Ok(match options {
            Some(options) => serde_json::from_str::<ImportOptions>(&options)?.credit(),
            None => Credit::default(),
        })
    }
}
