use std::collections::HashSet;

use chrono::{DateTime, SecondsFormat, Utc};
use raw_pipeline::hdr::SourceHdrKind;
use uuid::Uuid;

use super::*;

pub type ProbedSource = (Uuid, Option<SourceHdrKind>);

fn kind_name(kind: SourceHdrKind) -> &'static str {
    match kind {
        SourceHdrKind::GainMap => "gain_map",
        SourceHdrKind::Pq => "pq",
        SourceHdrKind::Hlg => "hlg",
    }
}

fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

impl EditsStore {
    pub async fn hdr_sources(&self, owner: Uuid) -> Result<HashSet<Uuid>, EditsStoreError> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT asset_id FROM hdr_probes WHERE user_id = ?1 AND kind IS NOT NULL",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().filter_map(|id| id.parse().ok()).collect())
    }

    pub async fn is_hdr_source(&self, owner: Uuid, source: Uuid) -> Result<bool, EditsStoreError> {
        let found: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM hdr_probes WHERE user_id = ?1 AND asset_id = ?2 AND kind IS NOT NULL",
        )
        .bind(owner.to_string())
        .bind(source.to_string())
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    pub async fn unprobed(
        &self,
        owner: Uuid,
        sources: &[Uuid],
    ) -> Result<Vec<Uuid>, EditsStoreError> {
        let ids: Vec<String> = sources.iter().map(Uuid::to_string).collect();
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT value FROM json_each(?2) WHERE value NOT IN \
             (SELECT asset_id FROM hdr_probes WHERE user_id = ?1)",
        )
        .bind(owner.to_string())
        .bind(serde_json::to_string(&ids)?)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().filter_map(|id| id.parse().ok()).collect())
    }

    pub async fn record_hdr_probes(
        &self,
        owner: Uuid,
        probed: &[ProbedSource],
        at: DateTime<Utc>,
    ) -> Result<(), EditsStoreError> {
        let owner = owner.to_string();
        let at = stamp(at);
        let mut tx = self.pool.begin().await?;
        for (source, kind) in probed {
            sqlx::query(
                "INSERT INTO hdr_probes (user_id, asset_id, kind, probed_at) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT (user_id, asset_id) \
                 DO UPDATE SET kind = excluded.kind, probed_at = excluded.probed_at",
            )
            .bind(&owner)
            .bind(source.to_string())
            .bind(kind.map(kind_name))
            .bind(&at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn hdr_scan_mark(
        &self,
        owner: Uuid,
    ) -> Result<Option<DateTime<Utc>>, EditsStoreError> {
        let mark: Option<String> =
            sqlx::query_scalar("SELECT created_after FROM hdr_scans WHERE user_id = ?1")
                .bind(owner.to_string())
                .fetch_optional(&self.pool)
                .await?;
        Ok(mark
            .and_then(|at| DateTime::parse_from_rfc3339(&at).ok())
            .map(|at| at.with_timezone(&Utc)))
    }

    pub async fn set_hdr_scan_mark(
        &self,
        owner: Uuid,
        created_after: DateTime<Utc>,
    ) -> Result<(), EditsStoreError> {
        sqlx::query(
            "INSERT INTO hdr_scans (user_id, created_after) VALUES (?1, ?2) \
             ON CONFLICT (user_id) DO UPDATE SET created_after = excluded.created_after",
        )
        .bind(owner.to_string())
        .bind(stamp(created_after))
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
