use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::*;
use crate::services::blob_store::is_unique_violation;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum ExportDestination {
    #[default]
    Download,
    Immich,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ExportPresetRecord {
    #[sqlx(try_from = "Hyphenated")]
    pub id: Uuid,
    pub name: String,
    #[sqlx(rename = "form_json", json)]
    pub form: serde_json::Value,
    pub destination: ExportDestination,
    pub replace_original: bool,
    pub is_default: bool,
    pub created_at: String,
    pub updated_at: String,
}

pub struct ExportPresetWrite<'a> {
    pub name: &'a str,
    pub form: &'a serde_json::Value,
    pub destination: Option<ExportDestination>,
    pub replace_original: Option<bool>,
}

#[derive(Debug)]
pub enum ExportPresetSaved {
    Saved(ExportPresetRecord),
    Duplicate,
    Missing,
}

const COLUMNS: &str =
    "id, name, form_json, destination, replace_original, is_default, created_at, updated_at";

impl EditsStore {
    pub async fn list_export_presets(
        &self,
        owner: Uuid,
    ) -> Result<Vec<ExportPresetRecord>, EditsStoreError> {
        Ok(
            sqlx::query_as::<_, ExportPresetRecord>(AssertSqlSafe(format!(
                "SELECT {COLUMNS} FROM export_presets WHERE user_id = ?1 \
                 ORDER BY name COLLATE NOCASE, created_at"
            )))
            .bind(owner.to_string())
            .fetch_all(&self.pool)
            .await?,
        )
    }

    pub async fn create_export_preset(
        &self,
        owner: Uuid,
        preset: ExportPresetWrite<'_>,
    ) -> Result<ExportPresetSaved, EditsStoreError> {
        let now = Utc::now().to_rfc3339();
        let destination = preset.destination.unwrap_or_default();
        let replace_original =
            destination == ExportDestination::Immich && preset.replace_original.unwrap_or(false);
        let inserted = sqlx::query_as::<_, ExportPresetRecord>(AssertSqlSafe(format!(
            "INSERT INTO export_presets \
             (id, user_id, name, form_json, destination, replace_original, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7) \
             ON CONFLICT DO NOTHING RETURNING {COLUMNS}"
        )))
        .bind(Uuid::new_v4().to_string())
        .bind(owner.to_string())
        .bind(preset.name)
        .bind(serde_json::to_string(preset.form)?)
        .bind(destination)
        .bind(replace_original)
        .bind(&now)
        .fetch_optional(&self.pool)
        .await?;
        Ok(inserted.map_or(ExportPresetSaved::Duplicate, ExportPresetSaved::Saved))
    }

    pub async fn update_export_preset(
        &self,
        owner: Uuid,
        id: Uuid,
        preset: ExportPresetWrite<'_>,
    ) -> Result<ExportPresetSaved, EditsStoreError> {
        let updated = sqlx::query_as::<_, ExportPresetRecord>(AssertSqlSafe(format!(
            "UPDATE export_presets SET name = ?2, form_json = ?3, \
             destination = COALESCE(?4, destination), \
             replace_original = COALESCE(?4, destination) = 'immich' \
             AND COALESCE(?7, replace_original), updated_at = ?5 \
             WHERE user_id = ?6 AND id = ?1 RETURNING {COLUMNS}"
        )))
        .bind(id.to_string())
        .bind(preset.name)
        .bind(serde_json::to_string(preset.form)?)
        .bind(preset.destination)
        .bind(Utc::now().to_rfc3339())
        .bind(owner.to_string())
        .bind(preset.replace_original)
        .fetch_optional(&self.pool)
        .await;
        match updated {
            Ok(Some(record)) => Ok(ExportPresetSaved::Saved(record)),
            Ok(None) => Ok(ExportPresetSaved::Missing),
            Err(err) if is_unique_violation(&err) => Ok(ExportPresetSaved::Duplicate),
            Err(err) => Err(err.into()),
        }
    }

    pub async fn set_default_export_preset(
        &self,
        owner: Uuid,
        id: Option<Uuid>,
    ) -> Result<bool, EditsStoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "UPDATE export_presets SET is_default = 0 WHERE user_id = ?1 AND is_default = 1",
        )
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        if let Some(id) = id {
            let set = sqlx::query(
                "UPDATE export_presets SET is_default = 1 WHERE user_id = ?1 AND id = ?2",
            )
            .bind(owner.to_string())
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
            if set.rows_affected() == 0 {
                return Ok(false);
            }
        }
        tx.commit().await?;
        Ok(true)
    }

    pub async fn delete_export_preset(
        &self,
        owner: Uuid,
        id: Uuid,
    ) -> Result<bool, EditsStoreError> {
        let res = sqlx::query("DELETE FROM export_presets WHERE user_id = ?2 AND id = ?1")
            .bind(id.to_string())
            .bind(owner.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
