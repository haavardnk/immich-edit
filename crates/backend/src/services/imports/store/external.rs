use std::path::PathBuf;

use chrono::{Duration, Utc};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::{FileState, ImportStore, ImportStoreError};
use crate::services::imports::ImportOptions;

const ARRIVAL_DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingFile {
    pub import: Uuid,
    pub shot: i64,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unscanned {
    pub id: Uuid,
    pub written: i64,
    pub busy: bool,
}

impl ImportStore {
    pub async fn set_folder(&self, import: Uuid, path: &str) -> Result<(), ImportStoreError> {
        sqlx::query("INSERT INTO import_folders (import_id, path) VALUES (?1, ?2)")
            .bind(import.to_string())
            .bind(path)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn library(
        &self,
        owner: Uuid,
        import: Uuid,
    ) -> Result<Option<Uuid>, ImportStoreError> {
        let options = sqlx::query_scalar::<_, String>(
            "SELECT options_json FROM imports WHERE id = ?1 AND user_id = ?2",
        )
        .bind(import.to_string())
        .bind(owner.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(options) = options else {
            return Ok(None);
        };
        let options: ImportOptions = serde_json::from_str(&options)?;
        Ok(options.destination.map(|destination| destination.library))
    }

    pub async fn folder(&self, import: Uuid) -> Result<Option<PathBuf>, ImportStoreError> {
        let path =
            sqlx::query_scalar::<_, String>("SELECT path FROM import_folders WHERE import_id = ?1")
                .bind(import.to_string())
                .fetch_optional(&self.pool)
                .await?;
        Ok(path.map(PathBuf::from))
    }

    pub async fn finished_folders(&self) -> Result<Vec<(Uuid, PathBuf)>, ImportStoreError> {
        let rows = sqlx::query_as::<_, (Hyphenated, String)>(
            "SELECT import_id, path FROM import_folders d WHERE NOT EXISTS ( \
                 SELECT 1 FROM import_files f WHERE f.import_id = d.import_id \
                   AND f.state IN ('receiving', 'staged'))",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(import, path)| (import.into_uuid(), path.into()))
            .collect())
    }

    pub async fn forget_folder(&self, import: Uuid) -> Result<(), ImportStoreError> {
        sqlx::query("DELETE FROM import_folders WHERE import_id = ?1")
            .bind(import.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn aim(
        &self,
        import: Uuid,
        position: i64,
        target: &str,
        added: bool,
    ) -> Result<bool, ImportStoreError> {
        let aimed = sqlx::query(
            "UPDATE import_files SET target = ?3, added = ?4 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'staged'",
        )
        .bind(import.to_string())
        .bind(position)
        .bind(target)
        .bind(added)
        .execute(&self.pool)
        .await?;
        Ok(aimed.rows_affected() > 0)
    }

    pub async fn record_written(
        &self,
        import: Uuid,
        position: i64,
    ) -> Result<(), ImportStoreError> {
        sqlx::query(
            "UPDATE import_files SET state = ?3, updated_at = ?4 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'staged'",
        )
        .bind(import.to_string())
        .bind(position)
        .bind(FileState::Sent)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn unscanned(&self, owner: Uuid) -> Result<Vec<Unscanned>, ImportStoreError> {
        let rows = sqlx::query_as::<_, (Hyphenated, i64, bool)>(
            "SELECT i.id, COUNT(*), EXISTS ( \
                 SELECT 1 FROM job_items w JOIN jobs j ON j.id = w.job_id \
                 WHERE w.job_id = i.job_id AND w.status IN ('pending', 'running') \
                   AND j.status IN ('pending', 'running')) \
             FROM imports i JOIN import_files f ON f.import_id = i.id \
             WHERE i.user_id = ?1 AND i.finished_at IS NOT NULL \
               AND f.state = 'sent' AND f.target IS NOT NULL \
             GROUP BY i.id HAVING COUNT(*) > i.scanned",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, written, busy)| Unscanned {
                id: id.into_uuid(),
                written,
                busy,
            })
            .collect())
    }

    pub async fn is_last(&self, import: Uuid) -> Result<bool, ImportStoreError> {
        let more = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS (SELECT 1 FROM job_items w JOIN imports i ON i.job_id = w.job_id \
                            WHERE i.id = ?1 AND w.status = 'pending')",
        )
        .bind(import.to_string())
        .fetch_one(&self.pool)
        .await?;
        Ok(!more)
    }

    pub async fn mark_scanned(&self, import: Uuid, written: i64) -> Result<(), ImportStoreError> {
        sqlx::query("UPDATE imports SET scanned = ?2 WHERE id = ?1")
            .bind(import.to_string())
            .bind(written)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn waiting(&self, owner: Uuid) -> Result<Vec<WaitingFile>, ImportStoreError> {
        let since = Utc::now() - Duration::days(ARRIVAL_DAYS);
        let rows = sqlx::query_as::<_, (Hyphenated, i64, String)>(
            "SELECT f.import_id, f.shot, f.target FROM import_files f \
             JOIN imports i ON i.id = f.import_id \
             WHERE i.user_id = ?1 AND f.state = 'sent' AND f.target IS NOT NULL \
               AND f.asset_id IS NULL AND f.path NOT LIKE '%.xmp' AND f.updated_at > ?2 \
               AND NOT EXISTS (SELECT 1 FROM import_files o \
                               WHERE o.import_id = f.import_id AND o.shot = f.shot \
                                 AND o.state IN ('receiving', 'staged')) \
             ORDER BY f.import_id, f.shot, f.position",
        )
        .bind(owner.to_string())
        .bind(since.to_rfc3339())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(import, shot, target)| WaitingFile {
                import: import.into_uuid(),
                shot,
                target,
            })
            .collect())
    }

    pub async fn record_arrived(
        &self,
        import: Uuid,
        position: i64,
        asset: Uuid,
    ) -> Result<(), ImportStoreError> {
        sqlx::query(
            "UPDATE import_files SET asset_id = ?3 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'sent'",
        )
        .bind(import.to_string())
        .bind(position)
        .bind(asset.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn add_warnings(
        &self,
        import: Uuid,
        shot: i64,
        warnings: &[String],
    ) -> Result<(), ImportStoreError> {
        sqlx::query(
            "UPDATE job_items SET result_json = json_set(result_json, '$.warnings', ( \
                 SELECT json_group_array(value) FROM ( \
                     SELECT value FROM json_each(result_json, '$.warnings') \
                     UNION SELECT value FROM json_each(?3)))) \
             WHERE job_id = (SELECT job_id FROM imports WHERE id = ?1) AND position = ?2 \
               AND result_json IS NOT NULL",
        )
        .bind(import.to_string())
        .bind(shot)
        .bind(serde_json::to_string(warnings)?)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
