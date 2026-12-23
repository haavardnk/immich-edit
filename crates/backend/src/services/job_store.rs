use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;
use uuid::fmt::Hyphenated;

mod cancel;
mod credentials;
mod edit_pins;
mod eta;
mod finalize;
mod retry;

use crate::services::auth_store::AuthKind;
use crate::services::crypto::{InstanceCrypto, SecretBytes};

pub const IMPORT_JOB_KIND: &str = "import";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobLane {
    Render,
    Import,
}

#[derive(Debug, thiserror::Error)]
pub enum JobStoreError {
    #[error("db: {0}")]
    Db(#[from] sqlx::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("crypto: {0}")]
    Crypto(#[from] crate::services::crypto::CryptoError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum JobItemStatus {
    Waiting,
    Pending,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct JobRecord {
    #[sqlx(try_from = "Hyphenated")]
    pub id: Uuid,
    #[serde(skip)]
    #[sqlx(try_from = "Hyphenated")]
    pub user_id: Uuid,
    #[serde(skip)]
    pub server_epoch: i64,
    pub kind: String,
    pub status: JobStatus,
    #[sqlx(rename = "target_json", json)]
    pub target: serde_json::Value,
    #[sqlx(rename = "params_json", json)]
    pub params: serde_json::Value,
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    pub cancelled_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip)]
    pub started_at: Option<String>,
    #[serde(skip)]
    pub started_done: i64,
    #[serde(default)]
    #[sqlx(skip)]
    pub eta_secs: Option<u64>,
    #[serde(default)]
    #[sqlx(skip)]
    pub item_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct JobItemRecord {
    #[sqlx(try_from = "Hyphenated")]
    pub id: Uuid,
    #[sqlx(try_from = "Hyphenated")]
    pub job_id: Uuid,
    pub asset_id: String,
    pub status: JobItemStatus,
    pub error: Option<String>,
    #[sqlx(rename = "result_json", json(nullable))]
    pub result: Option<serde_json::Value>,
    pub idempotency_key: Option<String>,
    pub attempts: i64,
    pub position: i64,
    pub variant: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct NewJobItem {
    pub asset_id: String,
    pub idempotency_key: Option<String>,
    pub position: i64,
    pub variant: i64,
}

pub struct NewJob<'a> {
    pub owner: Uuid,
    pub server_epoch: i64,
    pub auth_session_id: Uuid,
    pub kind: &'a str,
    pub target: &'a serde_json::Value,
    pub params: &'a serde_json::Value,
    pub items: &'a [NewJobItem],
    pub cred: &'a [u8],
    pub auth_kind: AuthKind,
    pub pin_edits: bool,
    pub items_wait: bool,
}

#[derive(Clone)]
pub struct JobStore {
    pool: SqlitePool,
    crypto: Arc<InstanceCrypto>,
    events: broadcast::Sender<JobRecord>,
}

impl JobStore {
    pub fn new(pool: SqlitePool, crypto: Arc<InstanceCrypto>) -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            pool,
            crypto,
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<JobRecord> {
        self.events.subscribe()
    }

    fn publish(&self, job: &JobRecord) {
        let _ = self.events.send(job.clone());
    }

    pub async fn create_job(&self, job: NewJob<'_>) -> Result<JobRecord, JobStoreError> {
        let NewJob {
            owner,
            server_epoch,
            auth_session_id,
            kind,
            target,
            params,
            items,
            cred,
            auth_kind,
            pin_edits,
            items_wait,
        } = job;
        let id = Uuid::new_v4();
        let now = Utc::now().to_rfc3339();
        let target_json = serde_json::to_string(target)?;
        let params_json = serde_json::to_string(params)?;
        let total = items.len() as i64;
        let item_status = if items_wait {
            JobItemStatus::Waiting
        } else {
            JobItemStatus::Pending
        };

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO jobs (id, kind, status, target_json, params_json, total, completed, failed, created_at, updated_at, user_id, server_epoch, auth_session_id) \
             VALUES (?, ?, 'pending', ?, ?, ?, 0, 0, ?, ?, ?, ?, ?)",
        )
        .bind(id.to_string())
        .bind(kind)
        .bind(&target_json)
        .bind(&params_json)
        .bind(total)
        .bind(&now)
        .bind(&now)
        .bind(owner.to_string())
        .bind(server_epoch)
        .bind(auth_session_id.to_string())
        .execute(&mut *tx)
        .await?;

        self.insert_credential(&mut tx, id, cred, auth_kind).await?;

        for item in items {
            sqlx::query(
                "INSERT INTO job_items (id, job_id, asset_id, status, idempotency_key, attempts, position, variant, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, 0, ?, ?, ?, ?)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(id.to_string())
            .bind(&item.asset_id)
            .bind(item_status)
            .bind(item.idempotency_key.as_deref())
            .bind(item.position)
            .bind(item.variant)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }
        if pin_edits {
            edit_pins::pin_edits(&mut tx, id, owner).await?;
        }
        tx.commit().await?;

        let job = self.get_job(id).await?.ok_or(sqlx::Error::RowNotFound)?;
        self.publish(&job);
        Ok(job)
    }

    pub async fn get_job(&self, id: Uuid) -> Result<Option<JobRecord>, JobStoreError> {
        let job = sqlx::query_as::<_, JobRecord>(
            "SELECT id, kind, status, target_json, params_json, total, completed, failed, cancelled_at, created_at, updated_at, started_at, started_done, user_id, server_epoch \
             FROM jobs WHERE id = ?1",
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        Ok(job.map(|job| job.with_eta(Utc::now())))
    }

    pub async fn list_jobs(
        &self,
        owner: Uuid,
        limit: i64,
    ) -> Result<Vec<JobRecord>, JobStoreError> {
        let jobs = sqlx::query_as::<_, JobRecord>(
            "SELECT id, kind, status, target_json, params_json, total, completed, failed, cancelled_at, created_at, updated_at, started_at, started_done, user_id, server_epoch \
             FROM jobs WHERE user_id = ?2 ORDER BY created_at DESC LIMIT ?1",
        )
        .bind(limit)
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        let now = Utc::now();
        Ok(jobs.into_iter().map(|job| job.with_eta(now)).collect())
    }

    pub async fn list_items(&self, job_id: Uuid) -> Result<Vec<JobItemRecord>, JobStoreError> {
        Ok(sqlx::query_as::<_, JobItemRecord>(
            "SELECT id, job_id, asset_id, status, error, result_json, idempotency_key, attempts, position, variant, created_at, updated_at \
             FROM job_items WHERE job_id = ? ORDER BY position ASC, variant ASC, created_at ASC",
        )
        .bind(job_id.to_string())
        .fetch_all(&self.pool)
        .await?)
    }

    pub async fn release_item(&self, job_id: Uuid, asset_id: &str) -> Result<bool, JobStoreError> {
        let released = sqlx::query(
            "UPDATE job_items SET status = 'pending', updated_at = ? \
             WHERE job_id = ? AND asset_id = ? AND status = 'waiting' \
               AND EXISTS (SELECT 1 FROM jobs WHERE id = job_id AND status IN ('pending', 'running'))",
        )
        .bind(Utc::now().to_rfc3339())
        .bind(job_id.to_string())
        .bind(asset_id)
        .execute(&self.pool)
        .await?;
        Ok(released.rows_affected() > 0)
    }

    pub async fn claim_next_item(
        &self,
        lane: JobLane,
    ) -> Result<Option<JobItemRecord>, JobStoreError> {
        let now = Utc::now().to_rfc3339();
        let item = sqlx::query_as::<_, JobItemRecord>(
            "UPDATE job_items \
             SET status = 'running', attempts = attempts + 1, updated_at = ? \
             WHERE id = ( \
                 SELECT ji.id FROM job_items ji \
                 JOIN jobs j ON j.id = ji.job_id \
                 WHERE ji.status = 'pending' \
                   AND j.status IN ('pending', 'running') \
                   AND j.cancelled_at IS NULL \
                   AND (j.kind = ?) = ? \
                 ORDER BY ji.created_at ASC, ji.position ASC, ji.variant ASC LIMIT 1 \
             ) \
             RETURNING id, job_id, asset_id, status, error, result_json, idempotency_key, attempts, position, variant, created_at, updated_at",
        )
        .bind(&now)
        .bind(IMPORT_JOB_KIND)
        .bind(lane == JobLane::Import)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(item) = &item {
            let changed = sqlx::query(
                "UPDATE jobs SET status = 'running', updated_at = ?1, started_at = ?1, started_done = completed + failed \
                 WHERE id = ?2 AND status = 'pending'",
            )
            .bind(&now)
            .bind(item.job_id.to_string())
            .execute(&self.pool)
            .await?;
            if changed.rows_affected() > 0
                && let Some(job) = self.get_job(item.job_id).await?
            {
                self.publish(&job);
            }
        }
        Ok(item)
    }

    pub async fn clear_finished(&self, owner: Uuid) -> Result<Vec<(Uuid, String)>, JobStoreError> {
        let owner_str = owner.to_string();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query(
            "DELETE FROM job_items WHERE job_id IN (SELECT id FROM jobs WHERE user_id = ?1 AND status NOT IN ('pending', 'running'))",
        )
        .bind(&owner_str)
        .execute(&mut *tx)
        .await?;
        let cleared = sqlx::query_as::<_, (Hyphenated, String)>(
            "DELETE FROM jobs WHERE user_id = ?1 AND status NOT IN ('pending', 'running') \
             RETURNING id, kind",
        )
        .bind(&owner_str)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(cleared
            .into_iter()
            .map(|(id, kind)| (id.into_uuid(), kind))
            .collect())
    }

    pub async fn requeue_running(&self) -> Result<u64, JobStoreError> {
        let now = Utc::now().to_rfc3339();
        let items = sqlx::query(
            "UPDATE job_items SET status = 'pending', updated_at = ? WHERE status = 'running'",
        )
        .bind(&now)
        .execute(&self.pool)
        .await?;
        sqlx::query("UPDATE jobs SET status = 'pending', updated_at = ? WHERE status = 'running'")
            .bind(&now)
            .execute(&self.pool)
            .await?;
        Ok(items.rows_affected())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::services::crypto::InstanceCrypto;
    use crate::services::edits_store::EditsStore;
    use serde_json::json;

    pub(in crate::services) async fn store() -> JobStore {
        let edits = EditsStore::migrated_memory().await.expect("memory store");
        let dir = tempfile::tempdir().unwrap();
        let crypto = std::sync::Arc::new(
            InstanceCrypto::load_or_create(&dir.path().join("instance.key"), false).unwrap(),
        );
        std::mem::forget(dir);
        JobStore::new(edits.pool(), crypto)
    }

    pub(super) fn item(asset_id: &str, position: i64, variant: i64) -> NewJobItem {
        NewJobItem {
            asset_id: asset_id.to_string(),
            idempotency_key: None,
            position,
            variant,
        }
    }

    async fn seed(
        store: &JobStore,
        kind: &str,
        items: &[NewJobItem],
        items_wait: bool,
    ) -> JobRecord {
        store
            .create_job(NewJob {
                owner: Uuid::nil(),
                server_epoch: 1,
                auth_session_id: Uuid::nil(),
                kind,
                target: &json!(null),
                params: &json!(null),
                items,
                cred: b"test-key",
                auth_kind: AuthKind::ApiKey,
                pin_edits: false,
                items_wait,
            })
            .await
            .unwrap()
    }

    fn numbered(ids: &[&str]) -> Vec<NewJobItem> {
        (1_i64..)
            .zip(ids)
            .map(|(position, id)| item(id, position, 0))
            .collect()
    }

    pub(in crate::services) async fn create_kind(
        store: &JobStore,
        kind: &str,
        ids: &[&str],
    ) -> JobRecord {
        seed(store, kind, &numbered(ids), false).await
    }

    pub(super) async fn create(store: &JobStore, ids: &[&str]) -> JobRecord {
        create_kind(store, "test", ids).await
    }

    pub(super) async fn create_items(store: &JobStore, items: &[NewJobItem]) -> JobRecord {
        seed(store, "test", items, false).await
    }

    pub(super) async fn claim(store: &JobStore) -> Option<JobItemRecord> {
        store.claim_next_item(JobLane::Render).await.unwrap()
    }

    #[tokio::test]
    async fn each_lane_claims_only_its_own_kinds() {
        let store = store().await;
        let import = create_kind(&store, IMPORT_JOB_KIND, &["file"]).await;
        let export = create(&store, &["photo"]).await;

        for (lane, job) in [(JobLane::Render, export), (JobLane::Import, import)] {
            let claimed = store.claim_next_item(lane).await.unwrap().unwrap();
            assert_eq!(claimed.job_id, job.id, "{lane:?}");
            assert!(store.claim_next_item(lane).await.unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn a_job_stays_open_until_its_waiting_items_are_done() {
        let store = store().await;
        let job = seed(&store, "test", &numbered(&["a", "b"]), true).await;
        assert_eq!((job.total, job.status), (2, JobStatus::Pending));
        assert!(claim(&store).await.is_none());

        for (id, status) in [("b", JobStatus::Running), ("a", JobStatus::Completed)] {
            assert!(store.job_credential(job.id).await.unwrap().is_some());
            assert!(store.release_item(job.id, id).await.unwrap());
            assert!(!store.release_item(job.id, id).await.unwrap());
            store.requeue_running().await.unwrap();
            let claimed = claim(&store).await.unwrap();
            assert_eq!(claimed.asset_id, id);
            assert!(claim(&store).await.is_none());
            store.complete_item(claimed.id, &json!({})).await.unwrap();
            assert_eq!(store.get_job(job.id).await.unwrap().unwrap().status, status);
        }
        assert!(store.job_credential(job.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn a_cancelled_job_releases_no_waiting_item() {
        let store = store().await;
        let job = seed(&store, "test", &numbered(&["a"]), true).await;
        store.cancel_job(job.id).await.unwrap();
        assert!(!store.release_item(job.id, "a").await.unwrap());
        assert!(store.job_credential(job.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn create_and_claim_drains_items() {
        let store = store().await;
        let job = create(&store, &["a", "b"]).await;
        assert_eq!(job.total, 2);
        assert_eq!(job.status, JobStatus::Pending);

        let first = claim(&store).await.unwrap();
        assert_eq!(first.status, JobItemStatus::Running);
        assert_eq!(first.attempts, 1);
        store
            .complete_item(first.id, &json!({"ok": true}))
            .await
            .unwrap();

        let second = claim(&store).await.unwrap();
        store.fail_item(second.id, "boom").await.unwrap();

        assert!(claim(&store).await.is_none());

        let done = store.get_job(job.id).await.unwrap().unwrap();
        assert_eq!(done.status, JobStatus::Completed);
        assert_eq!(done.completed, 1);
        assert_eq!(done.failed, 1);
    }

    #[tokio::test]
    async fn items_keep_their_selection_order() {
        let store = store().await;
        let job = create(&store, &["c", "a", "b"]).await;
        let listed: Vec<(String, i64)> = store
            .list_items(job.id)
            .await
            .unwrap()
            .into_iter()
            .map(|item| (item.asset_id, item.position))
            .collect();
        assert_eq!(listed, [("c".into(), 1), ("a".into(), 2), ("b".into(), 3)]);
        let claimed = claim(&store).await.unwrap();
        assert_eq!((claimed.asset_id.as_str(), claimed.position), ("c", 1));
    }

    #[tokio::test]
    async fn variants_of_a_photo_run_together_in_variant_order() {
        let store = store().await;
        let job = create_items(
            &store,
            &[
                item("b", 2, 1),
                item("a", 1, 1),
                item("b", 2, 0),
                item("a", 1, 0),
            ],
        )
        .await;
        let order = |items: Vec<JobItemRecord>| -> Vec<(String, i64, i64)> {
            items
                .into_iter()
                .map(|item| (item.asset_id, item.position, item.variant))
                .collect()
        };
        let want: Vec<(String, i64, i64)> = vec![
            ("a".into(), 1, 0),
            ("a".into(), 1, 1),
            ("b".into(), 2, 0),
            ("b".into(), 2, 1),
        ];

        assert_eq!(order(store.list_items(job.id).await.unwrap()), want);
        let mut claimed = Vec::new();
        while let Some(next) = claim(&store).await {
            claimed.push(next);
        }
        assert_eq!(order(claimed), want);
    }

    #[tokio::test]
    async fn cancel_blocks_further_claims() {
        let store = store().await;
        let job = create(&store, &["a", "b"]).await;
        assert!(store.cancel_job(job.id).await.unwrap());
        assert!(claim(&store).await.is_none());

        let cancelled = store.get_job(job.id).await.unwrap().unwrap();
        assert_eq!(cancelled.status, JobStatus::Cancelled);
        assert!(cancelled.cancelled_at.is_some());
        assert!(!store.cancel_job(job.id).await.unwrap());
    }

    #[tokio::test]
    async fn requeue_resets_running_state() {
        let store = store().await;
        let job = create(&store, &["a"]).await;
        let claimed = claim(&store).await.unwrap();
        assert_eq!(claimed.status, JobItemStatus::Running);

        let requeued = store.requeue_running().await.unwrap();
        assert_eq!(requeued, 1);

        let job = store.get_job(job.id).await.unwrap().unwrap();
        assert_eq!(job.status, JobStatus::Pending);
        let again = claim(&store).await.unwrap();
        assert_eq!(again.attempts, 2);
    }

    #[tokio::test]
    async fn credentials_are_dropped_when_a_job_settles() {
        for cancel in [false, true] {
            let store = store().await;
            let job = create(&store, &["a"]).await;
            assert!(store.job_credential(job.id).await.unwrap().is_some());

            if cancel {
                store.cancel_job(job.id).await.unwrap();
            } else {
                let claimed = claim(&store).await.unwrap();
                store
                    .complete_item(claimed.id, &json!({"ok": true}))
                    .await
                    .unwrap();
            }

            assert!(
                store.job_credential(job.id).await.unwrap().is_none(),
                "cancel={cancel}"
            );
        }
    }

    #[tokio::test]
    async fn corrupt_rows_are_rejected() {
        let cases = [
            (
                "UPDATE jobs SET user_id = 'not-a-uuid' WHERE id = ?",
                "user_id",
            ),
            ("UPDATE jobs SET status = 'weird' WHERE id = ?", "status"),
            (
                "UPDATE jobs SET target_json = '{' WHERE id = ?",
                "target_json",
            ),
        ];
        for (sql, expected) in cases {
            let store = store().await;
            let job = create(&store, &["a"]).await;
            sqlx::query(sql)
                .bind(job.id.to_string())
                .execute(&store.pool)
                .await
                .unwrap();
            let err = store.get_job(job.id).await.unwrap_err();
            match err {
                JobStoreError::Db(sqlx::Error::ColumnDecode { index, .. }) => {
                    assert!(index.contains(expected), "{index}")
                }
                other => panic!("expected column decode error, got {other}"),
            }
        }
    }

    #[tokio::test]
    async fn statuses_are_stored_as_lowercase_names() {
        let store = store().await;
        let jobs = [
            (JobStatus::Pending, "pending"),
            (JobStatus::Running, "running"),
            (JobStatus::Completed, "completed"),
            (JobStatus::Failed, "failed"),
            (JobStatus::Cancelled, "cancelled"),
        ];
        for (status, name) in jobs {
            let raw: String = sqlx::query_scalar("SELECT ?")
                .bind(status)
                .fetch_one(&store.pool)
                .await
                .unwrap();
            assert_eq!(raw, name);
            let back: JobStatus = sqlx::query_scalar("SELECT ?")
                .bind(name)
                .fetch_one(&store.pool)
                .await
                .unwrap();
            assert_eq!(back, status);
        }
        let items = [
            (JobItemStatus::Waiting, "waiting"),
            (JobItemStatus::Pending, "pending"),
            (JobItemStatus::Running, "running"),
            (JobItemStatus::Completed, "completed"),
            (JobItemStatus::Failed, "failed"),
        ];
        for (status, name) in items {
            let raw: String = sqlx::query_scalar("SELECT ?")
                .bind(status)
                .fetch_one(&store.pool)
                .await
                .unwrap();
            assert_eq!(raw, name);
        }
    }
}
