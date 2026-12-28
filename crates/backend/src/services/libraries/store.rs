use std::collections::HashMap;

use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use super::{ExternalLibrary, Sample};
use crate::immich::dto::Library;

#[derive(Debug, thiserror::Error)]
pub enum LibraryStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("uuid: {0}")]
    Uuid(#[from] uuid::Error),
}

#[derive(Debug, Clone)]
pub struct LibraryStore {
    pool: SqlitePool,
}

impl LibraryStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn list(&self) -> Result<Vec<ExternalLibrary>, LibraryStoreError> {
        sqlx::query("SELECT * FROM external_libraries ORDER BY name COLLATE NOCASE, id")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(library)
            .collect()
    }

    pub async fn replace(
        &self,
        libraries: &[Library],
        names: &HashMap<Uuid, String>,
    ) -> Result<(), LibraryStoreError> {
        let mut tx = self.pool.begin().await?;
        let ids: Vec<Uuid> = libraries.iter().map(|library| library.id).collect();
        sqlx::query(
            "DELETE FROM external_libraries WHERE id NOT IN (SELECT value FROM json_each(?1))",
        )
        .bind(serde_json::to_string(&ids)?)
        .execute(&mut *tx)
        .await?;
        for library in libraries {
            sqlx::query(
                "INSERT INTO external_libraries \
                 (id, owner_id, owner_name, name, paths_json, exclusions_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT (id) DO UPDATE SET \
                 confirmed = confirmed AND paths_json = excluded.paths_json, \
                 owner_id = excluded.owner_id, owner_name = excluded.owner_name, \
                 name = excluded.name, paths_json = excluded.paths_json, \
                 exclusions_json = excluded.exclusions_json",
            )
            .bind(library.id.to_string())
            .bind(library.owner_id.to_string())
            .bind(names.get(&library.owner_id).map_or("", String::as_str))
            .bind(&library.name)
            .bind(serde_json::to_string(&library.import_paths)?)
            .bind(serde_json::to_string(&library.exclusion_patterns)?)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn set_samples(&self, id: Uuid, samples: &[Sample]) -> Result<(), LibraryStoreError> {
        sqlx::query("UPDATE external_libraries SET samples_json = ?2 WHERE id = ?1")
            .bind(id.to_string())
            .bind(serde_json::to_string(samples)?)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn confirm(&self, id: Uuid) -> Result<bool, LibraryStoreError> {
        let done = sqlx::query("UPDATE external_libraries SET confirmed = 1 WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn clear(&self) -> Result<(), LibraryStoreError> {
        sqlx::query("DELETE FROM external_libraries")
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

fn library(row: &SqliteRow) -> Result<ExternalLibrary, LibraryStoreError> {
    let samples: Option<&str> = row.get("samples_json");
    Ok(ExternalLibrary {
        id: Uuid::parse_str(row.get("id"))?,
        owner_id: Uuid::parse_str(row.get("owner_id"))?,
        owner_name: row.get("owner_name"),
        name: row.get("name"),
        paths: serde_json::from_str(row.get("paths_json"))?,
        exclusions: serde_json::from_str(row.get("exclusions_json"))?,
        samples: samples.map(serde_json::from_str).transpose()?,
        confirmed: row.get("confirmed"),
    })
}
