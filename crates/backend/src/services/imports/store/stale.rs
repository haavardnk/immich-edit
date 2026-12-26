use std::collections::HashSet;

use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::{ImportStore, ImportStoreError};
use crate::services::job_store::abandon_jobs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaleFile {
    pub owner: Uuid,
    pub import: Uuid,
    pub position: i64,
}

impl ImportStore {
    pub async fn stale_partials(&self, cutoff: &str) -> Result<Vec<StaleFile>, ImportStoreError> {
        let rows = sqlx::query_as::<_, (Hyphenated, Hyphenated, i64)>(
            "SELECT i.user_id, f.import_id, f.position FROM import_files f \
             JOIN imports i ON i.id = f.import_id \
             WHERE f.state = 'receiving' AND f.received > 0 AND f.updated_at < ?1",
        )
        .bind(cutoff)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(owner, import, position)| StaleFile {
                owner: owner.into_uuid(),
                import: import.into_uuid(),
                position,
            })
            .collect())
    }

    pub async fn delete_idle(&self, cutoff: &str) -> Result<Vec<(Uuid, Uuid)>, ImportStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let rows = sqlx::query_as::<_, (Hyphenated, Hyphenated)>(
            "DELETE FROM imports WHERE created_at < ?1 AND NOT EXISTS ( \
                 SELECT 1 FROM import_files f WHERE f.import_id = imports.id \
                   AND (f.updated_at >= ?1 OR f.state IN ('staged', 'sent') OR f.received > 0)) \
             RETURNING user_id, id",
        )
        .bind(cutoff)
        .fetch_all(&mut *tx)
        .await?;
        abandon_jobs(&mut tx).await?;
        tx.commit().await?;
        Ok(rows
            .into_iter()
            .map(|(owner, id)| (owner.into_uuid(), id.into_uuid()))
            .collect())
    }

    pub async fn ids(&self) -> Result<HashSet<Uuid>, ImportStoreError> {
        let rows = sqlx::query_scalar::<_, Hyphenated>("SELECT id FROM imports")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(Hyphenated::into_uuid).collect())
    }
}
