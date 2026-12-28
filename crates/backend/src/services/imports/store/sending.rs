use uuid::Uuid;

use super::{FileState, ImportFile, ImportStore, ImportStoreError};
use crate::services::imports::ImportOptions;

#[derive(Debug, Clone)]
pub struct Shot {
    pub options: ImportOptions,
    pub total: i64,
    pub files: Vec<ImportFile>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PastFile {
    pub path: String,
    pub size: i64,
    pub captured_at: Option<String>,
    pub sha1: String,
    pub target: Option<String>,
    pub asset_id: Option<String>,
}

impl ImportStore {
    pub async fn open_shots(&self, id: Uuid) -> Result<Vec<i64>, ImportStoreError> {
        Ok(sqlx::query_scalar::<_, i64>(
            "SELECT DISTINCT shot FROM import_files \
             WHERE import_id = ?1 AND state IN ('receiving', 'staged') ORDER BY shot",
        )
        .bind(id.to_string())
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn shot(
        &self,
        owner: Uuid,
        id: Uuid,
        shot: i64,
    ) -> Result<Option<Shot>, ImportStoreError> {
        let row = sqlx::query_as::<_, (String, i64)>(
            "SELECT options_json, (SELECT MAX(shot) FROM import_files WHERE import_id = ?1) \
             FROM imports WHERE id = ?1 AND user_id = ?2 \
               AND EXISTS (SELECT 1 FROM import_files WHERE import_id = ?1 AND shot = ?3)",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .bind(shot)
        .fetch_optional(&self.pool)
        .await?;
        let Some((options, total)) = row else {
            return Ok(None);
        };
        let files = sqlx::query_as::<_, ImportFile>(files!(
            "WHERE import_id = ?1 AND shot = ?2 ORDER BY position"
        ))
        .bind(id.to_string())
        .bind(shot)
        .fetch_all(&self.pool)
        .await?;
        Ok(Some(Shot {
            options: serde_json::from_str(&options)?,
            total,
            files,
        }))
    }

    pub async fn mark_uploading(
        &self,
        id: Uuid,
        position: i64,
        uploading: bool,
    ) -> Result<bool, ImportStoreError> {
        let marked = sqlx::query(
            "UPDATE import_files SET added = ?3 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'staged'",
        )
        .bind(id.to_string())
        .bind(position)
        .bind(uploading)
        .execute(&self.pool)
        .await?;
        Ok(marked.rows_affected() > 0)
    }

    pub async fn mark_attached(&self, id: Uuid, shot: i64) -> Result<(), ImportStoreError> {
        sqlx::query(
            "UPDATE import_files SET attached = 1 \
             WHERE import_id = ?1 AND shot = ?2 AND state = 'sent'",
        )
        .bind(id.to_string())
        .bind(shot)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn record_sent(
        &self,
        id: Uuid,
        position: i64,
        asset: Uuid,
        added: bool,
    ) -> Result<(), ImportStoreError> {
        sqlx::query(
            "UPDATE import_files SET state = ?3, asset_id = ?4, added = ?5, updated_at = ?6 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'staged'",
        )
        .bind(id.to_string())
        .bind(position)
        .bind(FileState::Sent)
        .bind(asset.to_string())
        .bind(added)
        .bind(chrono::Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn past_files(
        &self,
        owner: Uuid,
        sizes: &[i64],
    ) -> Result<Vec<PastFile>, ImportStoreError> {
        Ok(sqlx::query_as::<_, PastFile>(
            "SELECT f.path, f.size, f.captured_at, f.sha1, f.target, f.asset_id FROM import_files f \
             JOIN imports i ON i.id = f.import_id \
             WHERE i.user_id = ?1 AND f.state = 'sent' AND f.sha1 IS NOT NULL \
               AND f.size IN (SELECT value FROM json_each(?2))",
        )
        .bind(owner.to_string())
        .bind(serde_json::to_string(sizes)?)
        .fetch_all(&self.pool)
        .await?)
    }
}
