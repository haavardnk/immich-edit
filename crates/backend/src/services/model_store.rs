use std::path::{Path, PathBuf};

use chrono::Utc;
use ml::{CatalogEntry, ModelKind, catalog};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::fs;
use uuid::Uuid;

use crate::services::blob_store;
use crate::services::cleanup::warn_unless_missing;
use crate::services::model_download::Downloaded;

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
pub struct ModelMeta {
    pub id: String,
    pub catalog_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub content_hash: String,
    pub aux_hash: Option<String>,
    pub size: u64,
    pub license: String,
    pub source_url: Option<String>,
    pub created_at: String,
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
        model: Downloaded,
        aux: Option<Downloaded>,
    ) -> Result<ModelMeta, ModelStoreError> {
        if model.len == 0 {
            return Err(ModelStoreError::Invalid("empty model file".into()));
        }
        if model.len > MAX_MODEL_BYTES {
            return Err(ModelStoreError::Invalid("model exceeds size limit".into()));
        }
        if model.hash != entry.sha256 {
            return Err(ModelStoreError::Checksum {
                id: entry.id.to_string(),
                expected: entry.sha256.to_string(),
                actual: model.hash.clone(),
            });
        }

        let mut aux_hash = None;
        if let Some(spec) = &entry.aux {
            let file = aux
                .as_ref()
                .ok_or_else(|| ModelStoreError::Invalid("missing second model file".into()))?;
            if file.len > MAX_MODEL_BYTES {
                return Err(ModelStoreError::Invalid("model exceeds size limit".into()));
            }
            if file.hash != spec.sha256 {
                return Err(ModelStoreError::Checksum {
                    id: format!("{} (second file)", entry.id),
                    expected: spec.sha256.to_string(),
                    actual: file.hash.clone(),
                });
            }
            fs::rename(&file.path, self.blob_path(&file.hash)).await?;
            aux_hash = Some(file.hash.clone());
        }

        let content_hash = model.hash.clone();
        fs::rename(&model.path, self.blob_path(&content_hash)).await?;

        if let Some(existing) = self.find_by_catalog(entry.id).await? {
            return Ok(existing);
        }

        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let size = (model.len + aux.as_ref().map_or(0, |a| a.len)) as i64;
        let result = sqlx::query(
            "INSERT INTO models (id, catalog_id, name, kind, content_hash, aux_hash, size, license, source_url, deleted, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?)",
        )
        .bind(&id)
        .bind(entry.id)
        .bind(entry.name)
        .bind(entry.kind.as_str())
        .bind(&content_hash)
        .bind(&aux_hash)
        .bind(size)
        .bind(entry.license)
        .bind(entry.url)
        .bind(&created_at)
        .execute(&self.pool)
        .await;

        if let Err(e) = result {
            if blob_store::is_unique_violation(&e) {
                return self
                    .find_by_catalog(entry.id)
                    .await?
                    .ok_or(ModelStoreError::NotFound);
            }
            return Err(ModelStoreError::Db(e));
        }

        Ok(ModelMeta {
            id,
            catalog_id: Some(entry.id.to_string()),
            name: entry.name.to_string(),
            kind: entry.kind.as_str().to_string(),
            content_hash,
            aux_hash,
            size: size as u64,
            license: entry.license.to_string(),
            source_url: Some(entry.url.to_string()),
            created_at,
        })
    }

    pub async fn find_by_catalog(
        &self,
        catalog_id: &str,
    ) -> Result<Option<ModelMeta>, ModelStoreError> {
        Ok(sqlx::query_as::<_, ModelMeta>(
            "SELECT id, catalog_id, name, kind, content_hash, aux_hash, size, license, source_url, created_at FROM models WHERE catalog_id = ? AND deleted = 0",
        )
        .bind(catalog_id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn resolve_path(&self, catalog_id: &str) -> Result<PathBuf, ModelStoreError> {
        Ok(self.resolve_paths(catalog_id).await?.0)
    }

    pub async fn resolve_paths(
        &self,
        catalog_id: &str,
    ) -> Result<(PathBuf, Option<PathBuf>), ModelStoreError> {
        let meta = self
            .find_by_catalog(catalog_id)
            .await?
            .ok_or(ModelStoreError::NotFound)?;
        let path = self.blob_path(&meta.content_hash);
        if !fs::try_exists(&path).await? {
            return Err(ModelStoreError::NotFound);
        }
        let aux = match &meta.aux_hash {
            Some(hash) => {
                let aux_path = self.blob_path(hash);
                if !fs::try_exists(&aux_path).await? {
                    return Err(ModelStoreError::NotFound);
                }
                Some(aux_path)
            }
            None => None,
        };
        Ok((path, aux))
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
        let blob = self.blob_path(&meta.content_hash);
        warn_unless_missing(fs::remove_file(&blob).await, &blob);
        if let Some(hash) = &meta.aux_hash {
            let aux = self.blob_path(hash);
            warn_unless_missing(fs::remove_file(&aux).await, &aux);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::edits_store::EditsStore;
    use ml::catalog;

    async fn store() -> (ModelStore, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let edits = EditsStore::migrated_memory().await.unwrap();
        let store = ModelStore::new(edits.pool(), dir.path()).unwrap();
        (store, dir)
    }

    fn entry() -> CatalogEntry {
        let mut e = catalog::find("ormbg").unwrap().clone();
        e.sha256 = "";
        e
    }

    async fn downloaded(store: &ModelStore, bytes: &[u8]) -> Downloaded {
        let path = store.dir().join(format!(".tmp-{}", Uuid::new_v4()));
        fs::write(&path, bytes).await.unwrap();
        Downloaded {
            path,
            hash: blob_store::content_hash(bytes),
            len: bytes.len() as u64,
        }
    }

    #[tokio::test]
    async fn sweeps_partial_downloads_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let models = dir.path().join("models");
        std::fs::create_dir_all(&models).unwrap();
        let partial = models.join(format!(".tmp-{}", Uuid::new_v4()));
        let blob = models.join("deadbeef.onnx");
        std::fs::write(&partial, b"half a model").unwrap();
        std::fs::write(&blob, b"a real blob").unwrap();

        let edits = EditsStore::migrated_memory().await.unwrap();
        ModelStore::new(edits.pool(), dir.path()).unwrap();

        assert!(!partial.exists(), "partial download survived the sweep");
        assert!(blob.exists(), "sweep removed an installed blob");
    }

    #[tokio::test]
    async fn rejects_checksum_mismatch() {
        let (store, _dir) = store().await;
        let entry = catalog::find("ormbg").unwrap();
        let file = downloaded(&store, b"not the real model").await;
        let err = store
            .install_downloaded(entry, file, None)
            .await
            .unwrap_err();
        assert!(matches!(err, ModelStoreError::Checksum { .. }));
    }

    #[tokio::test]
    async fn rejects_empty_model() {
        let (store, _dir) = store().await;
        let entry = catalog::find("ormbg").unwrap();
        let file = downloaded(&store, b"").await;
        let err = store
            .install_downloaded(entry, file, None)
            .await
            .unwrap_err();
        assert!(matches!(err, ModelStoreError::Invalid(_)));
    }

    #[tokio::test]
    async fn preference_requires_install_and_clears_on_remove() {
        let (store, _dir) = store().await;
        assert!(matches!(
            store.set_preferred("subject", "ormbg").await.unwrap_err(),
            ModelStoreError::NotFound
        ));

        let bytes = b"pretend onnx payload".to_vec();
        let mut e = entry();
        let hash = blob_store::content_hash(&bytes);
        e.sha256 = Box::leak(hash.into_boxed_str());
        let file = downloaded(&store, &bytes).await;
        store.install_downloaded(&e, file, None).await.unwrap();

        store.set_preferred("subject", "ormbg").await.unwrap();
        assert_eq!(
            store.preferred("subject").await.unwrap().as_deref(),
            Some("ormbg")
        );

        store.remove("ormbg").await.unwrap();
        assert!(store.preferred("subject").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn install_is_idempotent_and_resolvable() {
        let (store, _dir) = store().await;
        let bytes = b"pretend onnx payload".to_vec();
        let mut e = entry();
        let hash = blob_store::content_hash(&bytes);
        e.sha256 = Box::leak(hash.into_boxed_str());

        let first_file = downloaded(&store, &bytes).await;
        let second_file = downloaded(&store, &bytes).await;
        let first = store
            .install_downloaded(&e, first_file, None)
            .await
            .unwrap();
        let second = store
            .install_downloaded(&e, second_file, None)
            .await
            .unwrap();
        assert_eq!(first.id, second.id);
        assert!(store.find_by_catalog("ormbg").await.unwrap().is_some());

        let path = store.resolve_path("ormbg").await.unwrap();
        assert_eq!(tokio::fs::read(&path).await.unwrap(), bytes);

        store.remove("ormbg").await.unwrap();
        assert!(store.find_by_catalog("ormbg").await.unwrap().is_none());
        assert!(matches!(
            store.resolve_path("ormbg").await.unwrap_err(),
            ModelStoreError::NotFound
        ));
    }

    #[tokio::test]
    async fn prunes_models_that_left_the_catalog() {
        let (store, _dir) = store().await;
        let bytes = b"retired model".to_vec();
        let mut e = entry();
        let hash = blob_store::content_hash(&bytes);
        e.sha256 = Box::leak(hash.into_boxed_str());
        let file = downloaded(&store, &bytes).await;
        let meta = store.install_downloaded(&e, file, None).await.unwrap();
        let blob = store.blob_path(&meta.content_hash);
        sqlx::query("UPDATE models SET catalog_id = 'modnet' WHERE id = ?")
            .bind(&meta.id)
            .execute(&store.pool)
            .await
            .unwrap();
        store.set_preferred("people", "modnet").await.unwrap();

        assert_eq!(store.prune_retired().await.unwrap(), ["modnet"]);
        assert!(store.find_by_catalog("modnet").await.unwrap().is_none());
        assert!(store.preferred("people").await.unwrap().is_none());
        assert!(!blob.exists());
        assert!(store.prune_retired().await.unwrap().is_empty());
    }
}
