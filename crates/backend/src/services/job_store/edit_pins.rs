use raw_pipeline::edits::Edits;
use sqlx::{Row, SqliteConnection};
use uuid::Uuid;

use super::{JobStore, JobStoreError};
use crate::asset_key::AssetKey;

pub(super) async fn pin_edits(
    conn: &mut SqliteConnection,
    job_id: Uuid,
    owner: Uuid,
) -> Result<(), JobStoreError> {
    sqlx::query(
        "INSERT INTO job_edits (job_id, asset_id, edits_json) \
         SELECT ?1, e.asset_id, e.edits_json FROM edits e \
         WHERE e.user_id = ?2 AND e.asset_id IN (SELECT asset_id FROM job_items WHERE job_id = ?1)",
    )
    .bind(job_id.to_string())
    .bind(owner.to_string())
    .execute(conn)
    .await?;
    Ok(())
}

impl JobStore {
    pub async fn pinned_edits(
        &self,
        job_id: Uuid,
        asset_id: AssetKey,
    ) -> Result<Edits, JobStoreError> {
        let row =
            sqlx::query("SELECT edits_json FROM job_edits WHERE job_id = ?1 AND asset_id = ?2")
                .bind(job_id.to_string())
                .bind(asset_id.to_string())
                .fetch_optional(&self.pool)
                .await?;
        let Some(row) = row else {
            return Ok(Edits::default());
        };
        let edits_json: String = row.try_get("edits_json")?;
        Ok(serde_json::from_str(&edits_json)?)
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use serde_json::json;
    use sqlx::SqlitePool;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

    use super::*;
    use crate::services::auth_store::AuthKind;
    use crate::services::job_store::tests::{item, store};
    use crate::services::job_store::{JobRecord, NewJob, NewJobItem};

    const OWNER: Uuid = Uuid::nil();

    fn exposure(ev: f64) -> String {
        json!({ "basic": { "exposure_ev": ev } }).to_string()
    }

    async fn save_edits(pool: &SqlitePool, asset: AssetKey, json: &str) {
        sqlx::query(
            "INSERT INTO edits (user_id, asset_id, edits_json, renderer_version, created_at, \
             updated_at) VALUES (?1, ?2, ?3, 'r', 't', 't') \
             ON CONFLICT (user_id, asset_id) DO UPDATE SET edits_json = excluded.edits_json",
        )
        .bind(OWNER.to_string())
        .bind(asset.to_string())
        .bind(json)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn queue(store: &JobStore, assets: &[AssetKey], pin_edits: bool) -> JobRecord {
        let items: Vec<NewJobItem> = (1_i64..)
            .zip(assets)
            .map(|(position, asset)| item(&asset.to_string(), position, 0))
            .collect();
        store
            .create_job(NewJob {
                owner: OWNER,
                server_epoch: 1,
                auth_session_id: Uuid::nil(),
                kind: "download_zip",
                target: &json!(null),
                params: &json!(null),
                items: &items,
                cred: b"test-key",
                auth_kind: AuthKind::ApiKey,
                pin_edits,
                items_wait: false,
            })
            .await
            .unwrap()
    }

    async fn pin_count(store: &JobStore) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM job_edits")
            .fetch_one(&store.pool)
            .await
            .unwrap()
    }

    async fn pinned_ev(store: &JobStore, job: &JobRecord, asset: AssetKey) -> f64 {
        store
            .pinned_edits(job.id, asset)
            .await
            .unwrap()
            .basic
            .exposure_ev
    }

    #[tokio::test]
    async fn a_queued_job_keeps_the_edits_saved_when_it_was_queued() {
        let store = store().await;
        let edited = AssetKey::master(Uuid::new_v4());
        let unedited = AssetKey::master(Uuid::new_v4());
        save_edits(&store.pool, edited, &exposure(1.0)).await;
        let job = queue(&store, &[edited, unedited], true).await;
        save_edits(&store.pool, edited, &exposure(2.0)).await;
        save_edits(&store.pool, unedited, &exposure(3.0)).await;
        assert_eq!(pinned_ev(&store, &job, edited).await, 1.0);
        assert_eq!(pinned_ev(&store, &job, unedited).await, 0.0);
        let later = queue(&store, &[edited], true).await;
        assert_eq!(pinned_ev(&store, &later, edited).await, 2.0);
    }

    #[tokio::test]
    async fn a_job_that_pins_nothing_stores_no_edits() {
        let store = store().await;
        let edited = AssetKey::master(Uuid::new_v4());
        save_edits(&store.pool, edited, &exposure(1.0)).await;
        queue(&store, &[edited], false).await;
        assert_eq!(pin_count(&store).await, 0);
    }

    #[tokio::test]
    async fn clearing_a_finished_job_drops_its_pinned_edits() {
        let store = store().await;
        let edited = AssetKey::master(Uuid::new_v4());
        save_edits(&store.pool, edited, &exposure(1.0)).await;
        let job = queue(&store, &[edited], true).await;
        assert_eq!(pin_count(&store).await, 1);
        sqlx::query("DELETE FROM jobs WHERE id = ?1")
            .bind(job.id.to_string())
            .execute(&store.pool)
            .await
            .unwrap();
        assert_eq!(pin_count(&store).await, 0);
    }

    #[tokio::test]
    async fn export_jobs_queued_before_the_upgrade_pin_their_edits() {
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")
            .unwrap()
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        let migrator = sqlx::migrate!("./migrations");
        migrator.run_to(41, &pool).await.unwrap();
        let edited = AssetKey::master(Uuid::new_v4());
        save_edits(&pool, edited, &exposure(1.5)).await;
        let export = Uuid::new_v4();
        let paste = Uuid::new_v4();
        for (job, kind) in [(export, "export_immich"), (paste, "paste_edits")] {
            sqlx::query(
                "INSERT INTO jobs (id, kind, status, target_json, params_json, total, completed, \
                 failed, created_at, updated_at, user_id, server_epoch, auth_session_id) \
                 VALUES (?1, ?2, 'pending', 'null', 'null', 2, 0, 0, 't', 't', ?3, 1, ?3)",
            )
            .bind(job.to_string())
            .bind(kind)
            .bind(OWNER.to_string())
            .execute(&pool)
            .await
            .unwrap();
            for variant in [0, 1] {
                sqlx::query(
                    "INSERT INTO job_items (id, job_id, asset_id, status, attempts, position, \
                     variant, created_at, updated_at) VALUES (?1, ?2, ?3, 'pending', 0, 1, ?4, 't', 't')",
                )
                .bind(Uuid::new_v4().to_string())
                .bind(job.to_string())
                .bind(edited.to_string())
                .bind(variant)
                .execute(&pool)
                .await
                .unwrap();
            }
        }
        migrator.run(&pool).await.unwrap();
        save_edits(&pool, edited, &exposure(2.0)).await;
        let pinned: Vec<(String, String)> =
            sqlx::query_as("SELECT job_id, edits_json FROM job_edits")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(pinned, [(export.to_string(), exposure(1.5))]);
    }
}
