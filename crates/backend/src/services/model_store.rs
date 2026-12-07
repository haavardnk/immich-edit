use std::path::{Path, PathBuf};

use chrono::Utc;
use ml::{CatalogEntry, ModelKind, catalog};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::fs;
use uuid::Uuid;

use crate::services::blob_store;
use crate::services::cleanup::warn_unless_missing;
use crate::services::model_download::FetchedFiles;

mod files;
#[cfg(test)]
mod tests;

pub const MAX_MODEL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ModelStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("checksum mismatch for {id}: expected {expected}, got {actual}")]
    Checksum {
        id: String,
        expected: String,
        actual: String,
    },
    #[error("not found")]
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
struct ModelRow {
    id: String,
    catalog_id: Option<String>,
    name: String,
    kind: String,
    content_hash: String,
    size: u64,
    license: String,
    source_url: Option<String>,
    created_at: String,
    licence_accepted_by: Option<String>,
    licence_accepted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMeta {
    pub id: String,
    pub catalog_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub content_hash: String,
    pub extra_hashes: Vec<String>,
    pub size: u64,
    pub license: String,
    pub source_url: Option<String>,
    pub created_at: String,
    pub licence: Option<LicenceAcceptance>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenceAcceptance {
    pub by: String,
    pub at: String,
}

impl LicenceAcceptance {
    pub fn now(by: Uuid) -> Self {
        Self {
            by: by.to_string(),
            at: Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPaths {
    pub model: PathBuf,
    pub extra: Vec<PathBuf>,
}

impl ModelRow {
    fn into_meta(self, extra_hashes: Vec<String>) -> ModelMeta {
        let licence = match (self.licence_accepted_by, self.licence_accepted_at) {
            (Some(by), Some(at)) => Some(LicenceAcceptance { by, at }),
            _ => None,
        };
        ModelMeta {
            id: self.id,
            catalog_id: self.catalog_id,
            name: self.name,
            kind: self.kind,
            content_hash: self.content_hash,
            extra_hashes,
            size: self.size,
            license: self.license,
            source_url: self.source_url,
            created_at: self.created_at,
            licence,
        }
    }
}

#[derive(Clone)]
pub struct ModelStore {
    pool: SqlitePool,
    dir: PathBuf,
}

impl ModelStore {
    pub fn new(pool: SqlitePool, data_dir: &Path) -> Result<Self, ModelStoreError> {
        let dir = data_dir.join("models");
        std::fs::create_dir_all(&dir)?;
        sweep_partial_downloads(&dir);
        Ok(Self { pool, dir })
    }

    pub fn blob_path(&self, content_hash: &str) -> PathBuf {
        self.dir.join(format!("{content_hash}.onnx"))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub async fn install_downloaded(
        &self,
        entry: &CatalogEntry,
        files: FetchedFiles,
        licence: Option<LicenceAcceptance>,
    ) -> Result<ModelMeta, ModelStoreError> {
        files::verify(entry, &files)?;
        let mut placed = Vec::with_capacity(files.extra.len() + 1);
        let mut outcome = Ok(());
        for file in files.extra.iter().chain(std::iter::once(&files.model)) {
            outcome = fs::rename(&file.path, self.blob_path(&file.hash)).await;
            if outcome.is_err() {
                break;
            }
            placed.push(file.hash.clone());
        }
        let result = match outcome {
            Ok(()) => self.record(entry, &files, licence).await,
            Err(err) => Err(err.into()),
        };
        if let Err(err) = &result {
            tracing::warn!(model = entry.id, error = %err, "model install failed after placing its files");
        }
        self.discard_unreferenced(&placed).await;
        result
    }

    async fn record(
        &self,
        entry: &CatalogEntry,
        files: &FetchedFiles,
        licence: Option<LicenceAcceptance>,
    ) -> Result<ModelMeta, ModelStoreError> {
        let content_hash = files.model.hash.clone();
        let extra_hashes: Vec<String> = files.extra.iter().map(|f| f.hash.clone()).collect();
        let size = files.model.len + files.extra.iter().map(|f| f.len).sum::<u64>();
        if let Some(existing) = self.find_by_catalog(entry.id).await? {
            return Ok(existing);
        }

        let meta = ModelMeta {
            id: Uuid::new_v4().to_string(),
            catalog_id: Some(entry.id.to_string()),
            name: entry.name.to_string(),
            kind: entry.kind.as_str().to_string(),
            content_hash,
            extra_hashes,
            size,
            license: entry.license.to_string(),
            source_url: Some(entry.url.to_string()),
            created_at: Utc::now().to_rfc3339(),
            licence,
        };
        if let Err(e) = self.insert_row(&meta).await {
            if blob_store::is_unique_violation(&e) {
                return self
                    .find_by_catalog(entry.id)
                    .await?
                    .ok_or(ModelStoreError::NotFound);
            }
            return Err(ModelStoreError::Db(e));
        }
        Ok(meta)
    }

    async fn discard_unreferenced(&self, hashes: &[String]) {
        for hash in hashes {
            match files::referenced(&self.pool, hash).await {
                Ok(true) => {}
                Ok(false) => {
                    let blob = self.blob_path(hash);
                    warn_unless_missing(fs::remove_file(&blob).await, &blob);
                }
                Err(err) => {
                    tracing::warn!(%hash, error = %err, "could not check a model file before removing it");
                }
            }
        }
    }

    async fn insert_row(&self, meta: &ModelMeta) -> Result<(), sqlx::Error> {
        let licence = meta.licence.as_ref();
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO models (id, catalog_id, name, kind, content_hash, size, license, source_url, deleted, created_at, licence_accepted_by, licence_accepted_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?)",
        )
        .bind(&meta.id)
        .bind(&meta.catalog_id)
        .bind(&meta.name)
        .bind(&meta.kind)
        .bind(&meta.content_hash)
        .bind(meta.size as i64)
        .bind(&meta.license)
        .bind(&meta.source_url)
        .bind(&meta.created_at)
        .bind(licence.map(|l| l.by.as_str()))
        .bind(licence.map(|l| l.at.as_str()))
        .execute(&mut *tx)
        .await?;
        files::insert(&mut tx, &meta.id, &meta.extra_hashes).await?;
        tx.commit().await
    }

    pub async fn find_by_catalog(
        &self,
        catalog_id: &str,
    ) -> Result<Option<ModelMeta>, ModelStoreError> {
        let row = sqlx::query_as::<_, ModelRow>(
            "SELECT id, catalog_id, name, kind, content_hash, size, license, source_url, created_at, licence_accepted_by, licence_accepted_at FROM models WHERE catalog_id = ? AND deleted = 0",
        )
        .bind(catalog_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let extra = files::extra_hashes(&self.pool, &row.id).await?;
        Ok(Some(row.into_meta(extra)))
    }

    pub async fn resolve_path(&self, catalog_id: &str) -> Result<PathBuf, ModelStoreError> {
        Ok(self.resolve_paths(catalog_id).await?.model)
    }

    pub async fn resolve_paths(&self, catalog_id: &str) -> Result<ModelPaths, ModelStoreError> {
        let meta = self
            .find_by_catalog(catalog_id)
            .await?
            .ok_or(ModelStoreError::NotFound)?;
        let wanted = catalog::find(catalog_id).map_or(meta.extra_hashes.len(), |e| e.extra.len());
        if meta.extra_hashes.len() != wanted {
            return Err(ModelStoreError::NotFound);
        }
        let model = self.existing_blob(&meta.content_hash).await?;
        let mut extra = Vec::with_capacity(meta.extra_hashes.len());
        for hash in &meta.extra_hashes {
            extra.push(self.existing_blob(hash).await?);
        }
        Ok(ModelPaths { model, extra })
    }

    async fn existing_blob(&self, hash: &str) -> Result<PathBuf, ModelStoreError> {
        let path = self.blob_path(hash);
        if !fs::try_exists(&path).await? {
            return Err(ModelStoreError::NotFound);
        }
        Ok(path)
    }

    pub async fn remove(&self, catalog_id: &str) -> Result<(), ModelStoreError> {
        let meta = self
            .find_by_catalog(catalog_id)
            .await?
            .ok_or(ModelStoreError::NotFound)?;
        sqlx::query("UPDATE models SET deleted = 1 WHERE id = ?")
            .bind(&meta.id)
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM model_prefs WHERE catalog_id = ?")
            .bind(catalog_id)
            .execute(&self.pool)
            .await?;
        let hashes: Vec<String> = std::iter::once(meta.content_hash)
            .chain(meta.extra_hashes)
            .collect();
        self.discard_unreferenced(&hashes).await;
        Ok(())
    }

    pub async fn prune_retired(&self) -> Result<Vec<String>, ModelStoreError> {
        let installed: Vec<String> = sqlx::query_scalar(
            "SELECT catalog_id FROM models WHERE deleted = 0 AND catalog_id IS NOT NULL",
        )
        .fetch_all(&self.pool)
        .await?;
        let retired: Vec<String> = installed
            .into_iter()
            .filter(|id| catalog::find(id).is_none())
            .collect();
        for id in &retired {
            self.remove(id).await?;
        }
        Ok(retired)
    }

    pub async fn resolve_installed(
        &self,
        kind: ModelKind,
    ) -> Result<Option<String>, ModelStoreError> {
        if let Some(id) = self.preferred(kind.as_str()).await?
            && self.find_by_catalog(&id).await?.is_some()
        {
            return Ok(Some(id));
        }
        let candidates = catalog::default_for(kind)
            .into_iter()
            .chain(catalog::for_kind(kind));
        for entry in candidates {
            if self.find_by_catalog(entry.id).await?.is_some() {
                return Ok(Some(entry.id.to_string()));
            }
        }
        Ok(None)
    }

    pub async fn preferred(&self, kind: &str) -> Result<Option<String>, ModelStoreError> {
        Ok(
            sqlx::query_scalar("SELECT catalog_id FROM model_prefs WHERE kind = ?")
                .bind(kind)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    pub async fn set_preferred(&self, kind: &str, catalog_id: &str) -> Result<(), ModelStoreError> {
        if self.find_by_catalog(catalog_id).await?.is_none() {
            return Err(ModelStoreError::NotFound);
        }
        sqlx::query(
            "INSERT INTO model_prefs (kind, catalog_id, updated_at) VALUES (?, ?, ?) \
             ON CONFLICT(kind) DO UPDATE SET catalog_id = excluded.catalog_id, updated_at = excluded.updated_at",
        )
        .bind(kind)
        .bind(catalog_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

fn sweep_partial_downloads(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let stale = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".tmp-"))
        });
    for path in stale {
        match std::fs::remove_file(&path) {
            Ok(()) => tracing::info!(path = %path.display(), "removed partial model download"),
            Err(err) => {
                tracing::warn!(path = %path.display(), %err, "failed to remove partial download")
            }
        }
    }
}
