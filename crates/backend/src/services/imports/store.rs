use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::ImportOptions;
use crate::services::job_store::release_shots;

macro_rules! files {
    ($tail:literal) => {
        concat!(
            "SELECT position, shot, path, size, modified_at, captured_at, received, state, ",
            "asset_id, added, restore, attached, updated_at, sha1, target ",
            "FROM import_files ",
            $tail
        )
    };
}

mod credit;
mod external;
mod sending;
mod stale;

pub use external::WaitingFile;
pub use sending::{PastFile, Shot};

#[derive(Debug, thiserror::Error)]
pub enum ImportStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("options: {0}")]
    Options(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum FileState {
    Receiving,
    Staged,
    Sent,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct NewImportFile {
    pub shot: i64,
    pub path: String,
    pub size: i64,
    pub modified_at: Option<String>,
    pub captured_at: Option<String>,
    pub restore: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ImportFile {
    pub position: i64,
    pub shot: i64,
    pub path: String,
    pub size: i64,
    pub modified_at: Option<String>,
    pub captured_at: Option<String>,
    pub received: i64,
    pub state: FileState,
    pub asset_id: Option<String>,
    pub added: bool,
    #[serde(skip)]
    pub restore: bool,
    #[serde(skip)]
    pub attached: bool,
    #[serde(skip)]
    pub updated_at: String,
    #[serde(skip)]
    pub sha1: Option<String>,
    #[serde(skip)]
    pub target: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ImportSummary {
    #[sqlx(try_from = "Hyphenated")]
    pub id: Uuid,
    pub name: String,
    pub created_at: String,
    pub finished_at: Option<String>,
    pub job_id: Option<String>,
    pub paused: bool,
    pub total: i64,
    pub staged: i64,
    pub sent: i64,
    pub size: i64,
    pub received: i64,
    pub library_root: Option<String>,
    pub waiting: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportRecord {
    #[serde(flatten)]
    pub summary: ImportSummary,
    pub files: Vec<ImportFile>,
}

#[derive(Debug, Clone)]
pub struct FileSlot {
    pub file: ImportFile,
    pub finished: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Reserved {
    pub size: u64,
    pub missing: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress<'a> {
    pub received: i64,
    pub state: FileState,
    pub sha1: Option<&'a str>,
}

macro_rules! summary {
    ($tail:literal) => {
        concat!(
            "SELECT i.id, i.name, i.created_at, i.finished_at, i.job_id, COUNT(f.position) AS total, ",
            "EXISTS (SELECT 1 FROM jobs j WHERE j.id = i.job_id AND j.status IN ('pending', 'running') ",
            "AND NOT EXISTS (SELECT 1 FROM job_credentials c WHERE c.job_id = j.id)) AS paused, ",
            "COALESCE(SUM(f.state = 'sent'), 0) AS sent, ",
            "COALESCE(SUM(f.state = 'staged'), 0) AS staged, COALESCE(SUM(f.size), 0) AS size, ",
            "COALESCE(SUM(f.received), 0) AS received, ",
            "json_extract(i.options_json, '$.destination.root') AS library_root, ",
            "COALESCE(SUM(f.state = 'sent' AND f.target IS NOT NULL AND f.asset_id IS NULL ",
            "AND f.path NOT LIKE '%.xmp'), 0) AS waiting ",
            "FROM imports i LEFT JOIN import_files f ON f.import_id = i.id ",
            $tail
        )
    };
}

#[derive(Clone)]
pub struct ImportStore {
    pool: SqlitePool,
}

impl ImportStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn create(
        &self,
        owner: Uuid,
        name: &str,
        files: &[NewImportFile],
        options: &ImportOptions,
    ) -> Result<Uuid, ImportStoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO imports (id, user_id, created_at, options_json, name) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .bind(&now)
        .bind(serde_json::to_string(options)?)
        .bind(name)
        .execute(&mut *tx)
        .await?;
        for (position, file) in files.iter().enumerate() {
            sqlx::query(
                "INSERT INTO import_files (import_id, position, path, size, modified_at, captured_at, updated_at, shot, restore) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )
            .bind(id.to_string())
            .bind(position as i64)
            .bind(&file.path)
            .bind(file.size)
            .bind(file.modified_at.as_deref())
            .bind(file.captured_at.as_deref())
            .bind(&now)
            .bind(file.shot)
            .bind(file.restore)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(id)
    }

    pub async fn list(&self, owner: Uuid) -> Result<Vec<ImportSummary>, ImportStoreError> {
        Ok(sqlx::query_as::<_, ImportSummary>(summary!(
            "WHERE i.user_id = ?1 AND NOT i.hidden GROUP BY i.id ORDER BY i.created_at DESC"
        ))
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get(
        &self,
        owner: Uuid,
        id: Uuid,
    ) -> Result<Option<ImportRecord>, ImportStoreError> {
        let summary = sqlx::query_as::<_, ImportSummary>(summary!(
            "WHERE i.id = ?1 AND i.user_id = ?2 GROUP BY i.id"
        ))
        .bind(id.to_string())
        .bind(owner.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some(summary) = summary else {
            return Ok(None);
        };
        let files =
            sqlx::query_as::<_, ImportFile>(files!("WHERE import_id = ?1 ORDER BY position"))
                .bind(id.to_string())
                .fetch_all(&self.pool)
                .await?;
        Ok(Some(ImportRecord { summary, files }))
    }

    pub async fn file(
        &self,
        owner: Uuid,
        id: Uuid,
        position: i64,
    ) -> Result<Option<FileSlot>, ImportStoreError> {
        let row = sqlx::query_as::<_, (Option<String>,)>(
            "SELECT finished_at FROM imports WHERE id = ?1 AND user_id = ?2",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .fetch_optional(&self.pool)
        .await?;
        let Some((finished_at,)) = row else {
            return Ok(None);
        };
        let file =
            sqlx::query_as::<_, ImportFile>(files!("WHERE import_id = ?1 AND position = ?2"))
                .bind(id.to_string())
                .bind(position)
                .fetch_optional(&self.pool)
                .await?;
        Ok(file.map(|file| FileSlot {
            file,
            finished: finished_at.is_some(),
        }))
    }

    pub async fn record_progress(
        &self,
        id: Uuid,
        position: i64,
        progress: Progress<'_>,
    ) -> Result<bool, ImportStoreError> {
        let mut tx = self.pool.begin().await?;
        let shot = sqlx::query_scalar::<_, i64>(
            "UPDATE import_files SET received = ?3, state = ?4, sha1 = ?5, updated_at = ?6 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'receiving' \
               AND EXISTS (SELECT 1 FROM imports WHERE id = ?1 AND finished_at IS NULL) \
             RETURNING shot",
        )
        .bind(id.to_string())
        .bind(position)
        .bind(progress.received)
        .bind(progress.state)
        .bind(progress.sha1)
        .bind(Utc::now().to_rfc3339())
        .fetch_optional(&mut *tx)
        .await?;
        if progress.state == FileState::Staged && shot.is_some() {
            release_shots(&mut tx, id, shot).await?;
        }
        tx.commit().await?;
        Ok(shot.is_some())
    }

    pub async fn restart(
        &self,
        id: Uuid,
        position: i64,
        idle_since: DateTime<Utc>,
    ) -> Result<bool, ImportStoreError> {
        let restarted = sqlx::query(
            "UPDATE import_files SET received = 0 \
             WHERE import_id = ?1 AND position = ?2 AND state = 'receiving' AND updated_at < ?3",
        )
        .bind(id.to_string())
        .bind(position)
        .bind(idle_since.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(restarted.rows_affected() > 0)
    }

    pub async fn finish(
        &self,
        owner: Uuid,
        id: Uuid,
    ) -> Result<Option<Vec<i64>>, ImportStoreError> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let found = sqlx::query(
            "UPDATE imports SET finished_at = COALESCE(finished_at, ?3) WHERE id = ?1 AND user_id = ?2",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        if found.rows_affected() == 0 {
            return Ok(None);
        }
        sqlx::query(
            "UPDATE import_files SET state = 'skipped', received = 0, updated_at = ?2 \
             WHERE import_id = ?1 AND (state = 'receiving' OR (state = 'staged' AND path LIKE '%.xmp' \
               AND NOT EXISTS (SELECT 1 FROM import_files p WHERE p.import_id = ?1 \
                 AND p.shot = import_files.shot AND p.path NOT LIKE '%.xmp' \
                 AND p.state IN ('staged', 'sent'))))",
        )
        .bind(id.to_string())
        .bind(&now)
        .execute(&mut *tx)
        .await?;
        release_shots(&mut tx, id, None).await?;
        let skipped = sqlx::query_scalar::<_, i64>(
            "SELECT position FROM import_files WHERE import_id = ?1 AND state = 'skipped'",
        )
        .bind(id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(skipped))
    }

    pub async fn delete_unsent(&self, owner: Uuid, id: Uuid) -> Result<bool, ImportStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let found = sqlx::query(
            "UPDATE imports SET hidden = 1, finished_at = COALESCE(finished_at, ?3) \
             WHERE id = ?1 AND user_id = ?2",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;
        if found.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM import_files WHERE import_id = ?1 AND state != 'sent'")
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM imports WHERE id = ?1 \
             AND NOT EXISTS (SELECT 1 FROM import_files WHERE import_id = ?1)",
        )
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn reserved(&self) -> Result<Reserved, ImportStoreError> {
        let (size, missing) = sqlx::query_as::<_, (i64, i64)>(
            "SELECT COALESCE(SUM(size), 0), COALESCE(SUM(size - received), 0) FROM import_files \
             WHERE (state = 'staged' OR (state = 'receiving' AND received > 0)) \
               AND import_id NOT IN (SELECT import_id FROM import_folders)",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(Reserved {
            size: size.max(0) as u64,
            missing: missing.max(0) as u64,
        })
    }

    pub async fn unfinished_files(
        &self,
    ) -> Result<std::collections::HashMap<Uuid, i64>, ImportStoreError> {
        let rows = sqlx::query_as::<_, (Hyphenated, i64)>(
            "SELECT i.user_id, COUNT(*) FROM import_files f JOIN imports i ON i.id = f.import_id \
             WHERE f.state = 'staged' OR (f.state = 'receiving' AND f.received > 0) \
             GROUP BY i.user_id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(owner, count)| (owner.into_uuid(), count))
            .collect())
    }
}
