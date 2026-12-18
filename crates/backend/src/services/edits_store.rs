use chrono::Utc;
use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::Edits;
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, SqliteConnection, SqliteExecutor, SqlitePool, Transaction};
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use crate::asset_key::AssetKey;

pub const RENDERER_VERSION: &str = "0.1.0";
const SCHEMA_VERSION: i64 = 2;

mod appearance;
mod asset_checks;
mod copies;
mod export_jobs;
mod export_output_lookup;
mod export_outputs;
mod export_presets;
mod hdr_probes;
mod history;
mod places;
mod pool;
mod preferences;
mod presets;
mod purge;
mod raster_refs;
mod saved_views;
mod snapshots;

pub use appearance::{Appearance, AppearanceMode};
pub use asset_checks::AssetCheck;
pub use copies::CopyRecord;
pub use export_jobs::{ExportJobBaseline, ExportJobCompletion};
pub use export_output_lookup::{ExportOutputQuery, RecordedExport};
pub use export_outputs::{ExportOutput, ExportOutputKey};
pub use export_presets::{
    ExportDestination, ExportPresetRecord, ExportPresetSaved, ExportPresetWrite,
};
pub use hdr_probes::ProbedSource;
use history::HistoryMode;
pub use history::{EditHistoryEntry, RestoreOutcome};
pub use places::{
    MAX_SAVED_PLACES, PLACE_RADIUS_METRES, PlaceDraft, PlaceWrite, Point, RecentPlace, SavedPlace,
};
pub use preferences::{CropRatio, Preferences, PreferencesPatch, SectionEntry, TileOverlay};
pub use presets::PresetWrite;
pub use saved_views::SavedViewRecord;
pub use snapshots::EditSnapshot;

#[derive(Debug, thiserror::Error)]
pub enum EditsStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("migrate: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("virtual copy deleted or never created")]
    DeletedCopy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditRecord {
    pub schema_version: u32,
    pub asset_id: AssetKey,
    pub immich_updated_at: Option<String>,
    pub immich_checksum: Option<String>,
    pub renderer_version: String,
    pub manifest: EditManifest,
    pub updated_at: String,
    pub hash: String,
}

impl EditRecord {
    pub fn empty(asset_id: AssetKey) -> Self {
        Self {
            schema_version: SCHEMA_VERSION as u32,
            asset_id,
            immich_updated_at: None,
            immich_checksum: None,
            renderer_version: RENDERER_VERSION.into(),
            manifest: EditManifest::default(),
            updated_at: String::new(),
            hash: Edits::default().stable_hash(),
        }
    }
}

#[derive(Debug, Default)]
pub struct EditWrite<'a> {
    pub manifest: EditManifest,
    pub immich_updated_at: Option<String>,
    pub immich_checksum: Option<String>,
    pub action: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditedAssetEntry {
    pub id: AssetKey,
    pub hash: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hdr: bool,
    #[serde(skip)]
    pub ai_denoise: bool,
}

#[derive(Debug)]
pub enum WriteOutcome<T> {
    Written(T),
    Conflict(EditRecord),
}

async fn fetch_record<'e, E: SqliteExecutor<'e>>(
    exec: E,
    owner: Uuid,
    asset_id: AssetKey,
) -> Result<Option<EditRecord>, EditsStoreError> {
    let row = sqlx::query(
        "SELECT edits_json, schema_version, renderer_version, immich_updated_at, \
         immich_checksum, updated_at FROM edits WHERE user_id = ?2 AND asset_id = ?1",
    )
    .bind(asset_id.to_string())
    .bind(owner.to_string())
    .fetch_optional(exec)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let edits_json: String = row.try_get("edits_json")?;
    let schema_version: i64 = row.try_get("schema_version")?;
    let renderer_version: String = row.try_get("renderer_version")?;
    let immich_updated_at: Option<String> = row.try_get("immich_updated_at")?;
    let immich_checksum: Option<String> = row.try_get("immich_checksum")?;
    let updated_at: String = row.try_get("updated_at")?;
    let edits: Edits = serde_json::from_str(&edits_json)?;
    let hash = edits.stable_hash();
    Ok(Some(EditRecord {
        schema_version: schema_version as u32,
        asset_id,
        immich_updated_at,
        immich_checksum,
        renderer_version,
        manifest: EditManifest::from_edits(&edits),
        updated_at,
        hash,
    }))
}

async fn upsert_edits(
    conn: &mut SqliteConnection,
    owner: Uuid,
    asset_id: AssetKey,
    edits_json: &str,
    immich_updated_at: Option<&str>,
    immich_checksum: Option<&str>,
    now: &str,
) -> Result<(), EditsStoreError> {
    sqlx::query(
        "INSERT INTO edits (user_id, asset_id, edits_json, schema_version, renderer_version, \
         immich_updated_at, immich_checksum, created_at, updated_at) \
         VALUES (?8, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7) \
         ON CONFLICT(user_id, asset_id) DO UPDATE SET \
           edits_json = excluded.edits_json, \
           schema_version = excluded.schema_version, \
           renderer_version = excluded.renderer_version, \
           immich_updated_at = excluded.immich_updated_at, \
           immich_checksum = excluded.immich_checksum, \
           updated_at = excluded.updated_at",
    )
    .bind(asset_id.to_string())
    .bind(edits_json)
    .bind(SCHEMA_VERSION)
    .bind(RENDERER_VERSION)
    .bind(immich_updated_at)
    .bind(immich_checksum)
    .bind(now)
    .bind(owner.to_string())
    .execute(conn)
    .await?;
    Ok(())
}

fn conflict_with(
    current: Option<EditRecord>,
    expected: &str,
    asset_id: AssetKey,
) -> Option<EditRecord> {
    let empty_hash = Edits::default().stable_hash();
    let actual = match &current {
        Some(record) if !record.hash.is_empty() => record.hash.as_str(),
        _ => empty_hash.as_str(),
    };
    if expected == actual {
        return None;
    }
    Some(current.unwrap_or_else(|| EditRecord::empty(asset_id)))
}

#[derive(Debug, Clone)]
pub struct EditsStore {
    pool: SqlitePool,
}

impl EditsStore {
    pub async fn get(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
    ) -> Result<Option<EditRecord>, EditsStoreError> {
        fetch_record(&self.pool, owner, asset_id).await
    }

    pub async fn get_edits_or_default(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
    ) -> Result<Edits, EditsStoreError> {
        let row = sqlx::query("SELECT edits_json FROM edits WHERE user_id = ?2 AND asset_id = ?1")
            .bind(asset_id.to_string())
            .bind(owner.to_string())
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else {
            return Ok(Edits::default());
        };
        let edits_json: String = row.try_get("edits_json")?;
        let edits: Edits = serde_json::from_str(&edits_json)?;
        Ok(edits)
    }

    pub async fn put(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        write: EditWrite<'_>,
    ) -> Result<EditRecord, EditsStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        copies::ensure_live(&mut tx, owner, asset_id).await?;
        let current = fetch_record(&mut *tx, owner, asset_id).await?;
        self.write_put(tx, owner, asset_id, current, write, HistoryMode::Append)
            .await
    }

    pub async fn put_if_match(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        expected: &str,
        write: EditWrite<'_>,
    ) -> Result<WriteOutcome<EditRecord>, EditsStoreError> {
        self.write_if_match(owner, asset_id, expected, write, HistoryMode::Append)
            .await
    }

    pub async fn amend_if_match(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        expected: &str,
        write: EditWrite<'_>,
    ) -> Result<WriteOutcome<EditRecord>, EditsStoreError> {
        self.write_if_match(owner, asset_id, expected, write, HistoryMode::AmendLatest)
            .await
    }

    async fn write_if_match(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        expected: &str,
        write: EditWrite<'_>,
        mode: HistoryMode,
    ) -> Result<WriteOutcome<EditRecord>, EditsStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        copies::ensure_live(&mut tx, owner, asset_id).await?;
        let current = fetch_record(&mut *tx, owner, asset_id).await?;
        if let Some(conflict) = conflict_with(current.clone(), expected, asset_id) {
            return Ok(WriteOutcome::Conflict(conflict));
        }
        let saved = self
            .write_put(tx, owner, asset_id, current, write, mode)
            .await?;
        Ok(WriteOutcome::Written(saved))
    }

    async fn write_put(
        &self,
        mut tx: Transaction<'static, Sqlite>,
        owner: Uuid,
        asset_id: AssetKey,
        current: Option<EditRecord>,
        write: EditWrite<'_>,
        mode: HistoryMode,
    ) -> Result<EditRecord, EditsStoreError> {
        let EditWrite {
            manifest,
            immich_updated_at,
            immich_checksum,
            action,
        } = write;
        let edits = manifest.to_edits().clamped();
        let hash = edits.stable_hash();
        let renderer_version = RENDERER_VERSION.to_string();
        let unchanged = current.as_ref().is_some_and(|c| c.hash == hash);
        if let Some(current) = current.filter(|c| {
            c.hash == hash
                && c.immich_updated_at == immich_updated_at
                && c.immich_checksum == immich_checksum
                && c.renderer_version == renderer_version
                && i64::from(c.schema_version) == SCHEMA_VERSION
        }) {
            return Ok(current);
        }
        let now = Utc::now().to_rfc3339();
        let edits_json = serde_json::to_string(&edits)?;
        upsert_edits(
            &mut tx,
            owner,
            asset_id,
            &edits_json,
            immich_updated_at.as_deref(),
            immich_checksum.as_deref(),
            &now,
        )
        .await?;
        if !unchanged {
            let entry = history::NewHistoryEntry {
                manifest_hash: &hash,
                edits_json: Some(&edits_json),
                deleted: false,
                action,
                created_at: &now,
            };
            match mode {
                HistoryMode::Append => {
                    history::write_history(&mut tx, owner, asset_id, entry).await?
                }
                HistoryMode::AmendLatest => {
                    history::amend_latest_history(&mut tx, owner, asset_id, entry).await?
                }
            }
            raster_refs::refresh_raster_refs(&mut tx, owner, asset_id).await?;
        }
        tx.commit().await?;
        Ok(EditRecord {
            schema_version: SCHEMA_VERSION as u32,
            asset_id,
            immich_updated_at,
            immich_checksum,
            renderer_version,
            manifest: EditManifest::from_edits(&edits),
            updated_at: now,
            hash,
        })
    }

    pub async fn list_edited_assets(
        &self,
        owner: Uuid,
    ) -> Result<Vec<EditedAssetEntry>, EditsStoreError> {
        let rows = sqlx::query(
            "SELECT asset_id, edits_json, updated_at FROM edits WHERE user_id = ?1 \
             ORDER BY updated_at DESC",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        let hdr_files = self.hdr_sources(owner).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let s: String = row.try_get("asset_id")?;
            let Ok(id) = s.parse::<AssetKey>() else {
                continue;
            };
            let edits_json: String = row.try_get("edits_json")?;
            let updated_at: String = row.try_get("updated_at")?;
            let Ok(edits) = serde_json::from_str::<Edits>(&edits_json) else {
                continue;
            };
            out.push(EditedAssetEntry {
                id,
                hash: edits.stable_hash(),
                updated_at,
                hdr: edits.hdr.enabled_for(hdr_files.contains(&id.source())),
                ai_denoise: edits.detail.clamped().ai_denoise_active(),
            });
        }
        Ok(out)
    }

    pub async fn delete(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        action: Option<&str>,
    ) -> Result<bool, EditsStoreError> {
        let tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        self.write_delete(tx, owner, asset_id, action).await
    }

    pub async fn delete_if_match(
        &self,
        owner: Uuid,
        asset_id: AssetKey,
        expected: &str,
        action: Option<&str>,
    ) -> Result<WriteOutcome<bool>, EditsStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let current = fetch_record(&mut *tx, owner, asset_id).await?;
        if let Some(conflict) = conflict_with(current, expected, asset_id) {
            return Ok(WriteOutcome::Conflict(conflict));
        }
        let deleted = self.write_delete(tx, owner, asset_id, action).await?;
        Ok(WriteOutcome::Written(deleted))
    }

    async fn write_delete(
        &self,
        mut tx: Transaction<'static, Sqlite>,
        owner: Uuid,
        asset_id: AssetKey,
        action: Option<&str>,
    ) -> Result<bool, EditsStoreError> {
        let res = sqlx::query("DELETE FROM edits WHERE user_id = ?2 AND asset_id = ?1")
            .bind(asset_id.to_string())
            .bind(owner.to_string())
            .execute(&mut *tx)
            .await?;
        let deleted = res.rows_affected() > 0;
        if deleted {
            let tombstone_hash = Edits::default().stable_hash();
            let now = Utc::now().to_rfc3339();
            let entry = history::NewHistoryEntry {
                manifest_hash: &tombstone_hash,
                edits_json: None,
                deleted: true,
                action,
                created_at: &now,
            };
            history::write_history(&mut tx, owner, asset_id, entry).await?;
            raster_refs::refresh_raster_refs(&mut tx, owner, asset_id).await?;
        }
        tx.commit().await?;
        Ok(deleted)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum ExportJobStatus {
    Pending,
    Uploaded,
    Completed,
}

#[derive(Debug, Clone, Copy)]
pub struct ExportJobKey<'a> {
    pub owner: Uuid,
    pub asset_id: AssetKey,
    pub key: &'a str,
}

#[derive(Debug, Clone)]
pub struct ExportJobRecord {
    pub request_hash: String,
    pub status: ExportJobStatus,
    pub immich_asset_id: Option<Uuid>,
    pub filename: Option<String>,
    pub upload_status: Option<String>,
    pub warnings: Vec<String>,
    pub original_trashed: bool,
    pub replaced_asset_id: Option<Uuid>,
    pub previous_asset_id: Option<Uuid>,
    pub replace_asset_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PresetRecord {
    #[sqlx(try_from = "Hyphenated")]
    pub id: Uuid,
    pub name: String,
    pub group_name: Option<String>,
    #[sqlx(rename = "manifest_json", json)]
    pub manifest: EditManifest,
    #[sqlx(rename = "tools_json", json)]
    pub tools: crate::services::edit_merge::MergeSections,
    pub created_at: String,
    pub updated_at: String,
    pub favorite: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset<'a>(
        name: &'a str,
        group_name: Option<&'a str>,
        manifest: &'a EditManifest,
    ) -> PresetWrite<'a> {
        PresetWrite {
            name,
            group_name,
            manifest,
            tools: crate::services::edit_merge::MergeSections::preset_default(),
        }
    }

    pub(super) const O: Uuid = Uuid::nil();

    pub(super) fn key() -> AssetKey {
        AssetKey::master(Uuid::new_v4())
    }

    fn uid() -> Uuid {
        Uuid::new_v4()
    }

    pub(super) async fn store() -> EditsStore {
        EditsStore::migrated_memory().await.unwrap()
    }

    fn manifest_with(edits: Edits) -> EditManifest {
        EditManifest::from_edits(&edits)
    }

    pub(super) fn manifest_with_exposure(exposure_ev: f64) -> EditManifest {
        manifest_with(Edits {
            basic: raw_pipeline::edits::BasicEdits {
                exposure_ev,
                ..Default::default()
            },
            ..Default::default()
        })
    }

    pub(super) fn write(manifest: EditManifest) -> EditWrite<'static> {
        EditWrite {
            manifest,
            ..Default::default()
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_if_match_writers_leave_one_winner() {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}/edits.db", dir.path().display());
        let s = EditsStore::connect(&url).await.unwrap();
        let id = key();
        let expected = Edits::default().stable_hash();

        let writers = (1..=8).map(|i| {
            let store = s.clone();
            let expected = expected.clone();
            tokio::spawn(async move {
                store
                    .put_if_match(
                        O,
                        id,
                        &expected,
                        write(manifest_with_exposure(i as f64 * 0.1)),
                    )
                    .await
                    .unwrap()
            })
        });
        let outcomes = futures_util::future::join_all(writers).await;
        let written = outcomes
            .into_iter()
            .filter(|o| matches!(o.as_ref().unwrap(), WriteOutcome::Written(_)))
            .count();
        if written != 1 {
            panic!("expected one winner, got {written}");
        }
    }

    #[tokio::test]
    async fn delete_if_match_rejects_a_stale_hash() {
        let s = store().await;
        let id = key();
        s.put(O, id, write(manifest_with_exposure(1.0)))
            .await
            .unwrap();
        let stale = Edits::default().stable_hash();
        let outcome = s.delete_if_match(O, id, &stale, None).await.unwrap();
        let WriteOutcome::Conflict(current) = outcome else {
            panic!("expected conflict");
        };
        if current.manifest.to_edits().basic.exposure_ev != 1.0 {
            panic!("conflict carries the wrong record");
        }
        if s.get(O, id).await.unwrap().is_none() {
            panic!("edits were deleted despite the conflict");
        }
    }

    #[tokio::test]
    async fn get_missing_returns_none() {
        let s = store().await;
        if s.get(O, key()).await.unwrap().is_some() {
            panic!("expected none");
        }
    }

    #[tokio::test]
    async fn put_then_get_roundtrips() {
        let s = store().await;
        let id = key();
        let manifest = manifest_with(Edits {
            basic: raw_pipeline::edits::BasicEdits {
                exposure_ev: 1.0,
                ..Default::default()
            },
            geometry: raw_pipeline::edits::GeometryEdits {
                rotate: 90,
                ..Default::default()
            },
            ..Default::default()
        });
        let saved = s
            .put(
                O,
                id,
                EditWrite {
                    manifest,
                    immich_updated_at: Some("2026-01-01T00:00:00Z".into()),
                    immich_checksum: Some("abc".into()),
                    action: None,
                },
            )
            .await
            .unwrap();
        if saved.asset_id != id {
            panic!("id");
        }
        let loaded = s.get(O, id).await.unwrap().unwrap();
        let edits = loaded.manifest.to_edits();
        if edits.basic.exposure_ev != 1.0 || edits.geometry.rotate != 90 {
            panic!("edits");
        }
        if loaded.immich_checksum.as_deref() != Some("abc") {
            panic!("checksum");
        }
    }

    #[tokio::test]
    async fn put_clamps_invalid_values() {
        let s = store().await;
        let id = key();
        let manifest = manifest_with(Edits {
            basic: raw_pipeline::edits::BasicEdits {
                exposure_ev: 99.0,
                ..Default::default()
            },
            geometry: raw_pipeline::edits::GeometryEdits {
                rotate: 33,
                ..Default::default()
            },
            ..Default::default()
        });
        let saved = s.put(O, id, write(manifest)).await.unwrap();
        let edits = saved.manifest.to_edits();
        if edits.basic.exposure_ev > 5.0 {
            panic!("not clamped: {}", edits.basic.exposure_ev);
        }
        if edits.geometry.rotate != 0 {
            panic!("rotate not snapped: {}", edits.geometry.rotate);
        }
    }

    #[tokio::test]
    async fn delete_removes() {
        let s = store().await;
        let id = key();
        s.put(O, id, EditWrite::default()).await.unwrap();
        if !s.delete(O, id, None).await.unwrap() {
            panic!("first delete");
        }
        if s.delete(O, id, None).await.unwrap() {
            panic!("second delete should be false");
        }
        if s.get(O, id).await.unwrap().is_some() {
            panic!("still present");
        }
    }

    #[tokio::test]
    async fn put_overwrites() {
        let s = store().await;
        let id = key();
        s.put(O, id, write(manifest_with_exposure(1.0)))
            .await
            .unwrap();
        s.put(O, id, write(manifest_with_exposure(2.0)))
            .await
            .unwrap();
        let loaded = s.get(O, id).await.unwrap().unwrap();
        if loaded.manifest.to_edits().basic.exposure_ev != 2.0 {
            panic!("overwrite");
        }
    }

    #[tokio::test]
    async fn migration_version_reports_latest() {
        let s = store().await;
        let v = s.migration_version().await.unwrap();
        if v.is_none() {
            panic!("missing");
        }
    }

    #[tokio::test]
    async fn export_job_roundtrip_and_complete() {
        let s = store().await;
        let asset = key();
        let new_id = uid();
        let job = ExportJobKey {
            owner: O,
            asset_id: asset,
            key: "k1",
        };
        s.put_export_job_uploaded(job, "h1", new_id, "f.jpg", "created", &["m1".into()])
            .await
            .unwrap();
        let r = s.get_export_job(job).await.unwrap().unwrap();
        if r.status != ExportJobStatus::Uploaded
            || r.immich_asset_id != Some(new_id)
            || r.request_hash != "h1"
            || r.warnings != vec!["m1".to_string()]
        {
            panic!("uploaded mismatch: {r:?}");
        }
        if r.original_trashed {
            panic!("trashed before completion: {r:?}");
        }
        let completion = ExportJobCompletion {
            warnings: &["w1".into()],
            original_trashed: true,
            replaced_asset_id: None,
            output: None,
        };
        s.complete_export_job(job, completion).await.unwrap();
        let r = s.get_export_job(job).await.unwrap().unwrap();
        if r.status != ExportJobStatus::Completed
            || r.warnings != vec!["w1".to_string()]
            || !r.original_trashed
        {
            panic!("completed mismatch: {r:?}");
        }
    }

    #[tokio::test]
    async fn export_job_missing_returns_none() {
        let s = store().await;
        let job = ExportJobKey {
            owner: O,
            asset_id: key(),
            key: "x",
        };
        if s.get_export_job(job).await.unwrap().is_some() {
            panic!("expected none");
        }
    }

    #[tokio::test]
    async fn export_job_statuses_decode_from_stored_names() {
        let s = store().await;
        let cases = [
            ("pending", ExportJobStatus::Pending),
            ("uploaded", ExportJobStatus::Uploaded),
            ("completed", ExportJobStatus::Completed),
        ];
        for (name, status) in cases {
            let decoded: ExportJobStatus = sqlx::query_scalar("SELECT ?")
                .bind(name)
                .fetch_one(&s.pool)
                .await
                .unwrap();
            if decoded != status {
                panic!("{name} decoded as {decoded:?}");
            }
        }
    }

    #[tokio::test]
    async fn preset_crud_roundtrips() {
        let s = store().await;
        let manifest = manifest_with(Edits {
            basic: raw_pipeline::edits::BasicEdits {
                exposure_ev: 0.5,
                ..Default::default()
            },
            ..Default::default()
        });
        let created = s
            .create_preset(O, &preset("Warm", Some("Looks"), &manifest))
            .await
            .unwrap();
        if created.name != "Warm" || created.group_name.as_deref() != Some("Looks") {
            panic!("create mismatch: {created:?}");
        }
        let fetched = s.get_preset(O, created.id).await.unwrap().unwrap();
        if fetched.manifest.to_edits().basic.exposure_ev != 0.5 {
            panic!("manifest not persisted");
        }
        let updated = s
            .update_preset(
                O,
                created.id,
                &preset("Cool", None, &EditManifest::default()),
            )
            .await
            .unwrap()
            .unwrap();
        if updated.name != "Cool" || updated.group_name.is_some() {
            panic!("update mismatch: {updated:?}");
        }
        let all = s.list_presets(O).await.unwrap();
        if all.len() != 1 {
            panic!("list len: {}", all.len());
        }
        if !s.delete_preset(O, created.id).await.unwrap() {
            panic!("delete returned false");
        }
        if s.get_preset(O, created.id).await.unwrap().is_some() {
            panic!("preset not deleted");
        }
    }

    #[tokio::test]
    async fn preset_favorite_survives_updates_without_touching_updated_at() {
        let s = store().await;
        let created = s
            .create_preset(O, &preset("Warm", None, &EditManifest::default()))
            .await
            .unwrap();
        if created.favorite {
            panic!("a new preset must not be a favourite");
        }
        let starred = s
            .set_preset_favorite(O, created.id, true)
            .await
            .unwrap()
            .unwrap();
        if !starred.favorite || starred.updated_at != created.updated_at {
            panic!("favourite must not bump updated_at: {starred:?}");
        }
        let renamed = s
            .update_preset(
                O,
                created.id,
                &preset("Cool", None, &EditManifest::default()),
            )
            .await
            .unwrap()
            .unwrap();
        if !renamed.favorite {
            panic!("an update must keep the favourite: {renamed:?}");
        }
        let other = Uuid::from_u128(7);
        if s.set_preset_favorite(other, created.id, false)
            .await
            .unwrap()
            .is_some()
        {
            panic!("another owner must not star the preset");
        }
        if !s.list_presets(O).await.unwrap()[0].favorite {
            panic!("another owner changed the favourite");
        }
    }

    #[tokio::test]
    async fn update_missing_preset_returns_none() {
        let s = store().await;
        let res = s
            .update_preset(O, uid(), &preset("x", None, &EditManifest::default()))
            .await
            .unwrap();
        if res.is_some() {
            panic!("expected none");
        }
    }

    #[tokio::test]
    async fn copy_indices_are_monotonic_and_never_reused() {
        let s = store().await;
        let source = uid();
        let first = s.create_copy(O, source, Some("Warm")).await.unwrap();
        let second = s.create_copy(O, source, None).await.unwrap();
        if first.id.to_string() != format!("{source}_1") {
            panic!("first id: {}", first.id);
        }
        if second.id.to_string() != format!("{source}_2") {
            panic!("second id: {}", second.id);
        }
        if first.name.as_deref() != Some("Warm") {
            panic!("name: {:?}", first.name);
        }
        if !s.delete_copy(O, first.id).await.unwrap() {
            panic!("delete returned false");
        }
        let third = s.create_copy(O, source, None).await.unwrap();
        if third.id.to_string() != format!("{source}_3") {
            panic!("third id: {}", third.id);
        }
        let listed: Vec<String> = s
            .list_copies(O, source)
            .await
            .unwrap()
            .iter()
            .map(|c| c.id.to_string())
            .collect();
        if listed != vec![second.id.to_string(), third.id.to_string()] {
            panic!("listed: {listed:?}");
        }
    }

    #[tokio::test]
    async fn delete_copy_cascades_edits_and_history() {
        let s = store().await;
        let source = uid();
        let copy = s.create_copy(O, source, None).await.unwrap();
        s.put(O, copy.id, EditWrite::default()).await.unwrap();
        if !s.delete_copy(O, copy.id).await.unwrap() {
            panic!("delete returned false");
        }
        if s.get(O, copy.id).await.unwrap().is_some() {
            panic!("edits survived");
        }
        if !s.list_history(O, copy.id).await.unwrap().is_empty() {
            panic!("history survived");
        }
        if s.list_copies(O, source)
            .await
            .unwrap()
            .iter()
            .any(|c| c.id == copy.id)
        {
            panic!("copy survived");
        }
        if s.delete_copy(O, copy.id).await.unwrap() {
            panic!("second delete reported success");
        }
    }

    #[tokio::test]
    async fn expand_copies_groups_by_source() {
        let s = store().await;
        let a = uid();
        let b = uid();
        let c = uid();
        s.create_copy(O, a, None).await.unwrap();
        s.create_copy(O, a, None).await.unwrap();
        s.create_copy(O, b, None).await.unwrap();
        let map = s.expand_copies(O, &[a, b, c]).await.unwrap();
        if map.get(&a).map(Vec::len) != Some(2) {
            panic!("a: {:?}", map.get(&a));
        }
        if map.get(&b).map(Vec::len) != Some(1) {
            panic!("b: {:?}", map.get(&b));
        }
        if map.contains_key(&c) {
            panic!("c should be absent");
        }
    }

    #[tokio::test]
    async fn rename_copy_returns_none_for_unknown_id() {
        let s = store().await;
        let res = s.rename_copy(O, key(), Some("x")).await.unwrap();
        if res.is_some() {
            panic!("expected none");
        }
    }
}
