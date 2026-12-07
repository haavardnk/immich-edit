use ml::{CatalogEntry, CatalogFile};
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::{MAX_MODEL_BYTES, ModelStoreError};
use crate::services::model_download::{Downloaded, FetchedFiles};

pub(super) fn verify(entry: &CatalogEntry, files: &FetchedFiles) -> Result<(), ModelStoreError> {
    if files.model.len == 0 {
        return Err(ModelStoreError::Invalid("empty model file".into()));
    }
    check(entry.id, "model", entry.sha256, &files.model)?;
    if files.extra.len() != entry.extra.len() {
        return Err(ModelStoreError::Invalid(format!(
            "expected {} extra model files, got {}",
            entry.extra.len(),
            files.extra.len()
        )));
    }
    for (index, (spec, file)) in entry.extra.iter().zip(&files.extra).enumerate() {
        check_extra(entry.id, index, spec, file)?;
    }
    Ok(())
}

fn check_extra(
    id: &str,
    index: usize,
    spec: &CatalogFile,
    file: &Downloaded,
) -> Result<(), ModelStoreError> {
    check(id, &format!("file {}", index + 2), spec.sha256, file)
}

fn check(id: &str, label: &str, expected: &str, file: &Downloaded) -> Result<(), ModelStoreError> {
    if file.len > MAX_MODEL_BYTES {
        return Err(ModelStoreError::Invalid("model exceeds size limit".into()));
    }
    if file.hash != expected {
        return Err(ModelStoreError::Checksum {
            id: format!("{id} ({label})"),
            expected: expected.to_string(),
            actual: file.hash.clone(),
        });
    }
    Ok(())
}

pub(super) async fn insert(
    tx: &mut Transaction<'_, Sqlite>,
    model_id: &str,
    hashes: &[String],
) -> Result<(), sqlx::Error> {
    for (index, hash) in hashes.iter().enumerate() {
        sqlx::query("INSERT INTO model_files (model_id, position, content_hash) VALUES (?, ?, ?)")
            .bind(model_id)
            .bind(index as i64 + 1)
            .bind(hash)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

pub(super) async fn extra_hashes(
    pool: &SqlitePool,
    model_id: &str,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar("SELECT content_hash FROM model_files WHERE model_id = ? ORDER BY position")
        .bind(model_id)
        .fetch_all(pool)
        .await
}

pub(super) async fn referenced(pool: &SqlitePool, hash: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM models WHERE content_hash = ?1 AND deleted = 0) \
         OR EXISTS (SELECT 1 FROM model_files f JOIN models m ON m.id = f.model_id \
                    WHERE f.content_hash = ?1 AND m.deleted = 0)",
    )
    .bind(hash)
    .fetch_one(pool)
    .await
}
