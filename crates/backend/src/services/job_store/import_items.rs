use super::*;

pub(in crate::services) async fn release_shots(
    conn: &mut SqliteConnection,
    import: Uuid,
    shot: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE job_items SET status = 'pending', updated_at = ?3 \
         WHERE status = 'waiting' AND (?2 IS NULL OR position = ?2) \
           AND job_id = (SELECT j.id FROM imports i JOIN jobs j ON j.id = i.job_id \
                         WHERE i.id = ?1 AND j.status IN ('pending', 'running')) \
           AND NOT EXISTS (SELECT 1 FROM import_files f WHERE f.import_id = ?1 \
                             AND f.shot = job_items.position AND f.state = 'receiving')",
    )
    .bind(import.to_string())
    .bind(shot)
    .bind(Utc::now().to_rfc3339())
    .execute(conn)
    .await?;
    Ok(())
}

pub(in crate::services) async fn abandon_jobs(
    conn: &mut SqliteConnection,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE jobs SET status = 'cancelled', cancelled_at = ?1, updated_at = ?1 \
         WHERE kind = 'import' AND status IN ('pending', 'running') \
           AND NOT EXISTS (SELECT 1 FROM imports i WHERE i.job_id = jobs.id)",
    )
    .bind(Utc::now().to_rfc3339())
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "DELETE FROM job_credentials WHERE job_id IN \
         (SELECT id FROM jobs WHERE kind = 'import' AND status = 'cancelled')",
    )
    .execute(conn)
    .await?;
    Ok(())
}

impl JobStore {
    pub async fn create_import_job(
        &self,
        import: Uuid,
        job: NewJob<'_>,
    ) -> Result<bool, JobStoreError> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let id = self.insert_job(&mut tx, job).await?;
        let attached = sqlx::query(
            "UPDATE imports SET job_id = ?2 WHERE id = ?1 AND NOT EXISTS ( \
                 SELECT 1 FROM jobs j WHERE j.id = imports.job_id \
                   AND j.status IN ('pending', 'running'))",
        )
        .bind(import.to_string())
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
        if attached.rows_affected() == 0 {
            return Ok(false);
        }
        release_shots(&mut tx, import, None).await?;
        tx.commit().await?;
        self.created(id).await?;
        Ok(true)
    }

    pub async fn postpone_item(&self, item_id: Uuid) -> Result<(), JobStoreError> {
        sqlx::query(
            "UPDATE job_items SET status = 'pending', created_at = ?2, updated_at = ?2 WHERE id = ?1",
        )
        .bind(item_id.to_string())
        .bind(Utc::now().to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
