use chrono::Utc;
use raw_pipeline::edit_manifest::EditManifest;
use uuid::Uuid;

use super::*;
use crate::services::edit_merge::MergeSections;

pub struct PresetWrite<'a> {
    pub name: &'a str,
    pub group_name: Option<&'a str>,
    pub manifest: &'a EditManifest,
    pub tools: MergeSections,
}

impl EditsStore {
    pub async fn list_presets(&self, owner: Uuid) -> Result<Vec<PresetRecord>, EditsStoreError> {
        Ok(sqlx::query_as::<_, PresetRecord>(
            "SELECT id, name, group_name, manifest_json, tools_json, created_at, updated_at, favorite \
             FROM presets WHERE user_id = ?1 ORDER BY group_name IS NULL, group_name, name",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn get_preset(
        &self,
        owner: Uuid,
        id: Uuid,
    ) -> Result<Option<PresetRecord>, EditsStoreError> {
        Ok(sqlx::query_as::<_, PresetRecord>(
            "SELECT id, name, group_name, manifest_json, tools_json, created_at, updated_at, favorite \
             FROM presets WHERE user_id = ?2 AND id = ?1",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn create_preset(
        &self,
        owner: Uuid,
        write: &PresetWrite<'_>,
    ) -> Result<PresetRecord, EditsStoreError> {
        let id = Uuid::new_v4();
        let now = Utc::now().to_rfc3339();
        let manifest_json = serde_json::to_string(write.manifest)?;
        let tools_json = serde_json::to_string(&write.tools)?;
        sqlx::query(
            "INSERT INTO presets (id, name, group_name, manifest_json, tools_json, schema_version, \
             created_at, updated_at, user_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
        )
        .bind(id.to_string())
        .bind(write.name)
        .bind(write.group_name)
        .bind(&manifest_json)
        .bind(&tools_json)
        .bind(write.manifest.schema_version as i64)
        .bind(&now)
        .bind(owner.to_string())
        .execute(&self.pool)
        .await?;
        Ok(PresetRecord {
            id,
            name: write.name.to_string(),
            group_name: write.group_name.map(str::to_string),
            manifest: write.manifest.clone(),
            tools: write.tools,
            created_at: now.clone(),
            updated_at: now,
            favorite: false,
        })
    }

    pub async fn update_preset(
        &self,
        owner: Uuid,
        id: Uuid,
        write: &PresetWrite<'_>,
    ) -> Result<Option<PresetRecord>, EditsStoreError> {
        let now = Utc::now().to_rfc3339();
        let manifest_json = serde_json::to_string(write.manifest)?;
        let tools_json = serde_json::to_string(&write.tools)?;
        let res = sqlx::query(
            "UPDATE presets SET name = ?2, group_name = ?3, manifest_json = ?4, tools_json = ?5, \
             schema_version = ?6, updated_at = ?7 WHERE user_id = ?8 AND id = ?1",
        )
        .bind(id.to_string())
        .bind(write.name)
        .bind(write.group_name)
        .bind(&manifest_json)
        .bind(&tools_json)
        .bind(write.manifest.schema_version as i64)
        .bind(&now)
        .bind(owner.to_string())
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Ok(None);
        }
        self.get_preset(owner, id).await
    }

    pub async fn set_preset_favorite(
        &self,
        owner: Uuid,
        id: Uuid,
        favorite: bool,
    ) -> Result<Option<PresetRecord>, EditsStoreError> {
        let res = sqlx::query("UPDATE presets SET favorite = ?3 WHERE user_id = ?2 AND id = ?1")
            .bind(id.to_string())
            .bind(owner.to_string())
            .bind(favorite)
            .execute(&self.pool)
            .await?;
        if res.rows_affected() == 0 {
            return Ok(None);
        }
        self.get_preset(owner, id).await
    }

    pub async fn delete_preset(&self, owner: Uuid, id: Uuid) -> Result<bool, EditsStoreError> {
        let res = sqlx::query("DELETE FROM presets WHERE user_id = ?2 AND id = ?1")
            .bind(id.to_string())
            .bind(owner.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
