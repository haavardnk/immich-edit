use chrono::Utc;
use uuid::Uuid;
use uuid::fmt::Hyphenated;

use super::*;

#[derive(Clone, Copy)]
pub struct JobSignIn<'a> {
    pub owner: Uuid,
    pub server_epoch: i64,
    pub session_id: Uuid,
    pub cred: &'a [u8],
    pub auth_kind: AuthKind,
}

impl JobStore {
    pub async fn pause_item(
        &self,
        item_id: Uuid,
        session: Option<&str>,
    ) -> Result<(), JobStoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE job_items SET status = 'pending', updated_at = ?2 WHERE id = ?1")
            .bind(item_id.to_string())
            .bind(Utc::now().to_rfc3339())
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM job_credentials WHERE job_id IN ( \
                 SELECT j.id FROM jobs j JOIN job_items ji ON ji.job_id = j.id \
                 WHERE ji.id = ?1 AND j.auth_session_id IS ?2)",
        )
        .bind(item_id.to_string())
        .bind(session)
        .execute(&mut *tx)
        .await?;
        let job = sqlx::query_scalar::<_, Hyphenated>("SELECT job_id FROM job_items WHERE id = ?1")
            .bind(item_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
        tx.commit().await?;
        self.publish_jobs(job.as_slice()).await
    }

    pub async fn resume_imports(&self, sign_in: JobSignIn<'_>) -> Result<(), JobStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let paused = sqlx::query_scalar::<_, Hyphenated>(
            "UPDATE jobs SET auth_session_id = ?3 \
             WHERE user_id = ?1 AND server_epoch = ?2 AND kind = ?4 \
               AND status IN ('pending', 'running') \
               AND NOT EXISTS (SELECT 1 FROM job_credentials c WHERE c.job_id = jobs.id) \
             RETURNING id",
        )
        .bind(sign_in.owner.to_string())
        .bind(sign_in.server_epoch)
        .bind(sign_in.session_id.to_string())
        .bind(IMPORT_JOB_KIND)
        .fetch_all(&mut *tx)
        .await?;
        for job in &paused {
            self.insert_credential(&mut tx, job.into_uuid(), sign_in.cred, sign_in.auth_kind)
                .await?;
        }
        tx.commit().await?;
        self.publish_jobs(&paused).await
    }

    async fn publish_jobs(&self, ids: &[Hyphenated]) -> Result<(), JobStoreError> {
        for id in ids {
            if let Some(job) = self.get_job(id.into_uuid()).await? {
                self.publish(&job);
            }
        }
        Ok(())
    }
}
