use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use lru::LruCache;
use raw_pipeline::dcp::{DCP_MAX_SOURCE_BYTES, DcpProfile};
use raw_pipeline::parse_dcp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::fs;
use uuid::Uuid;

use super::blob_store;
use camera::{camera_fits, exif_models, models_match, normalize_model};

mod bundle;
mod camera;

pub use bundle::BundleSync;

macro_rules! select_meta {
    ($rest:literal) => {
        concat!(
            "SELECT id, name, camera_model, copyright, bundled, retired, size, created_at",
            $rest
        )
    };
}

const PROFILE_CACHE_CAP: usize = 8;
const MATCH_CACHE_CAP: usize = 256;

#[derive(Debug, thiserror::Error)]
pub enum DcpStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("duplicate")]
    Duplicate(Box<DcpMeta>),
    #[error("not found")]
    NotFound,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct DcpMeta {
    pub id: String,
    pub name: String,
    pub camera_model: Option<String>,
    pub copyright: Option<String>,
    pub bundled: bool,
    pub retired: bool,
    pub size: u64,
    pub created_at: String,
    #[sqlx(skip)]
    pub replacement: Option<String>,
}

#[derive(Clone)]
pub struct DcpStore {
    pool: SqlitePool,
    dir: PathBuf,
    cache: Arc<Mutex<LruCache<String, Arc<DcpProfile>>>>,
    matches: Arc<Mutex<LruCache<String, Option<DcpRecord>>>>,
}

#[derive(Clone, sqlx::FromRow)]
struct DcpRecord {
    #[sqlx(flatten)]
    meta: DcpMeta,
    content_hash: String,
}

impl DcpStore {
    pub fn new(pool: SqlitePool, data_dir: &Path) -> Result<Self, DcpStoreError> {
        let dir = data_dir.join("dcp");
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            pool,
            dir,
            cache: Arc::new(Mutex::new(LruCache::new(
                NonZeroUsize::new(PROFILE_CACHE_CAP).unwrap(),
            ))),
            matches: Arc::new(Mutex::new(LruCache::new(
                NonZeroUsize::new(MATCH_CACHE_CAP).unwrap(),
            ))),
        })
    }

    fn blob_path(&self, content_hash: &str) -> PathBuf {
        self.dir.join(format!("{content_hash}.dcp"))
    }

    pub async fn import(
        &self,
        name: Option<&str>,
        camera: Option<&str>,
        bundled: bool,
        bytes: &[u8],
    ) -> Result<DcpMeta, DcpStoreError> {
        if bytes.len() > DCP_MAX_SOURCE_BYTES {
            return Err(DcpStoreError::Invalid("dcp source too large".into()));
        }
        let content_hash = blob_store::content_hash(bytes);
        if let Some(existing) = self.find_active_hash(&content_hash).await? {
            if existing.retired && !bundled {
                return self.adopt(existing).await;
            }
            return Err(DcpStoreError::Duplicate(Box::new(existing)));
        }
        let profile = parse_dcp(bytes).map_err(|e| DcpStoreError::Invalid(e.to_string()))?;
        let name = name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| profile.name.clone())
            .unwrap_or_else(|| "DCP profile".to_string());
        let camera_model = camera
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| profile.unique_camera_model.clone());
        let copyright = profile.copyright.clone();
        blob_store::write_blob_atomic(&self.blob_path(&content_hash), bytes).await?;
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .put(content_hash.clone(), Arc::new(profile));

        let id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let size = bytes.len() as i64;
        if let Err(e) = sqlx::query(
            "INSERT INTO dcp_profiles (id, name, camera_model, copyright, content_hash, size, bundled, deleted, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?)",
        )
        .bind(&id)
        .bind(&name)
        .bind(&camera_model)
        .bind(&copyright)
        .bind(&content_hash)
        .bind(size)
        .bind(bundled as i64)
        .bind(&created_at)
        .execute(&self.pool)
        .await
        {
            if blob_store::is_unique_violation(&e)
                && let Some(existing) = self.find_active_hash(&content_hash).await?
            {
                return Err(DcpStoreError::Duplicate(Box::new(existing)));
            }
            return Err(e.into());
        }
        self.clear_matches();

        Ok(DcpMeta {
            id,
            name,
            camera_model,
            copyright,
            bundled,
            retired: false,
            size: bytes.len() as u64,
            created_at,
            replacement: None,
        })
    }

    async fn adopt(&self, mut retired: DcpMeta) -> Result<DcpMeta, DcpStoreError> {
        sqlx::query("UPDATE dcp_profiles SET bundled = 0, retired = 0 WHERE id = ?")
            .bind(&retired.id)
            .execute(&self.pool)
            .await?;
        self.clear_matches();
        retired.bundled = false;
        retired.retired = false;
        Ok(retired)
    }

    pub async fn list(&self) -> Result<Vec<DcpMeta>, DcpStoreError> {
        let mut profiles = sqlx::query_as::<_, DcpMeta>(select_meta!(
            " FROM dcp_profiles WHERE deleted = 0 ORDER BY bundled ASC, name ASC"
        ))
        .fetch_all(&self.pool)
        .await?;
        for profile in profiles.iter_mut().filter(|profile| profile.retired) {
            let Some(camera) = profile.camera_model.as_deref() else {
                continue;
            };
            profile.replacement = self
                .match_camera_meta(camera)
                .await?
                .map(|replacement| replacement.id);
        }
        Ok(profiles)
    }

    pub async fn revision(&self) -> Result<String, DcpStoreError> {
        let rows = sqlx::query_as::<_, (String, String, Option<String>, i64, i64)>(
            "SELECT id, content_hash, camera_model, bundled, retired FROM dcp_profiles WHERE deleted = 0 ORDER BY id ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut digest = Sha256::new();
        for (id, content_hash, camera_model, bundled, retired) in rows {
            digest.update(id);
            digest.update(content_hash);
            digest.update(camera_model.unwrap_or_default());
            digest.update(bundled.to_le_bytes());
            digest.update(retired.to_le_bytes());
        }
        Ok(hex::encode(digest.finalize()))
    }

    async fn find_active_hash(&self, content_hash: &str) -> Result<Option<DcpMeta>, DcpStoreError> {
        Ok(sqlx::query_as::<_, DcpMeta>(select_meta!(
            " FROM dcp_profiles WHERE content_hash = ? AND deleted = 0"
        ))
        .bind(content_hash)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn soft_delete(&self, id: &str) -> Result<(), DcpStoreError> {
        let affected =
            sqlx::query("UPDATE dcp_profiles SET deleted = 1 WHERE id = ? AND deleted = 0")
                .bind(id)
                .execute(&self.pool)
                .await?
                .rows_affected();
        if affected == 0 {
            return Err(DcpStoreError::NotFound);
        }
        self.clear_matches();
        Ok(())
    }

    fn clear_matches(&self) {
        self.matches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub async fn load(&self, id: &str) -> Result<Arc<DcpProfile>, DcpStoreError> {
        let content_hash = self.active_hash(id).await?;
        self.load_hash(&content_hash).await
    }

    pub async fn source_bytes(&self, id: &str) -> Result<Vec<u8>, DcpStoreError> {
        let content_hash = self.active_hash(id).await?;
        Ok(fs::read(self.blob_path(&content_hash)).await?)
    }

    async fn active_hash(&self, id: &str) -> Result<String, DcpStoreError> {
        sqlx::query_scalar("SELECT content_hash FROM dcp_profiles WHERE id = ? AND deleted = 0")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DcpStoreError::NotFound)
    }

    pub async fn match_camera(
        &self,
        model: &str,
    ) -> Result<Option<(String, Arc<DcpProfile>)>, DcpStoreError> {
        match self.match_camera_record(model).await? {
            Some(record) => Ok(Some((
                record.meta.id,
                self.load_hash(&record.content_hash).await?,
            ))),
            None => Ok(None),
        }
    }

    pub async fn meta(&self, id: &str) -> Result<Option<DcpMeta>, DcpStoreError> {
        Ok(sqlx::query_as::<_, DcpMeta>(select_meta!(
            " FROM dcp_profiles WHERE id = ? AND deleted = 0"
        ))
        .bind(id)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn match_exif(
        &self,
        make: Option<&str>,
        model: &str,
    ) -> Result<Option<DcpMeta>, DcpStoreError> {
        for candidate in exif_models(make, model) {
            if let Some(profile) = self.match_camera_meta(&candidate).await? {
                return Ok(Some(profile));
            }
        }
        Ok(None)
    }

    pub async fn fitting_exif(
        &self,
        make: Option<&str>,
        model: &str,
    ) -> Result<Vec<String>, DcpStoreError> {
        let rows = sqlx::query_as::<_, (String, String)>(
            "SELECT id, camera_model FROM dcp_profiles WHERE camera_model IS NOT NULL AND deleted = 0 ORDER BY id ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter(|(_, camera)| camera_fits(camera, make, model))
            .map(|(id, _)| id)
            .collect())
    }

    pub async fn fits_exif(
        &self,
        id: &str,
        make: Option<&str>,
        model: Option<&str>,
    ) -> Result<bool, DcpStoreError> {
        let Some(profile) = self.meta(id).await? else {
            return Ok(false);
        };
        let Some(camera) = profile.camera_model else {
            return Ok(true);
        };
        Ok(model.is_some_and(|model| camera_fits(&camera, make, model)))
    }

    pub async fn match_camera_meta(&self, model: &str) -> Result<Option<DcpMeta>, DcpStoreError> {
        Ok(self
            .match_camera_record(model)
            .await?
            .map(|record| record.meta))
    }

    async fn match_camera_record(&self, model: &str) -> Result<Option<DcpRecord>, DcpStoreError> {
        let needle = normalize_model(model);
        if needle.is_empty() {
            return Ok(None);
        }
        if let Some(hit) = self
            .matches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&needle)
        {
            return Ok(hit.clone());
        }
        let found = sqlx::query_as::<_, DcpRecord>(select_meta!(
            ", content_hash FROM dcp_profiles WHERE camera_model IS NOT NULL AND deleted = 0 AND retired = 0 ORDER BY bundled ASC, created_at DESC, name ASC, id ASC"
        ))
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .find(|record| {
            record
                .meta
                .camera_model
                .as_deref()
                .is_some_and(|camera| models_match(camera, &needle))
        });
        self.matches
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .put(needle, found.clone());
        Ok(found)
    }

    async fn load_hash(&self, content_hash: &str) -> Result<Arc<DcpProfile>, DcpStoreError> {
        if let Some(p) = self
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(content_hash)
        {
            return Ok(p.clone());
        }
        let bytes = fs::read(self.blob_path(content_hash)).await?;
        let profile = parse_dcp(&bytes).map_err(|e| DcpStoreError::Invalid(e.to_string()))?;
        let profile = Arc::new(profile);
        self.cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .put(content_hash.to_string(), profile.clone());
        Ok(profile)
    }
}

#[cfg(test)]
mod tests;
