use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use super::purge::ASSET_TABLES;
use super::*;

const SOURCE_KEYS: &str = "asset_id >= ?2 AND asset_id < ?2 || '`'";

const EDITED_SOURCES: &str = "SELECT user_id, substr(asset_id, 1, 36) FROM edits \
     UNION SELECT user_id, substr(asset_id, 1, 36) FROM edits_history \
     UNION SELECT user_id, substr(asset_id, 1, 36) FROM edit_snapshots \
     UNION SELECT user_id, source_asset_id FROM asset_copies WHERE deleted = 0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetCheck {
    Present {
        owned: bool,
        checksum: Option<String>,
    },
    Missing,
}

fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Secs, true)
}

impl EditsStore {
    pub async fn edited_owners(&self) -> Result<Vec<Uuid>, EditsStoreError> {
        let rows: Vec<String> = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT DISTINCT user_id FROM ({EDITED_SOURCES})"
        )))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().filter_map(|id| id.parse().ok()).collect())
    }

    pub async fn edited_sources(&self, owner: Uuid) -> Result<Vec<Uuid>, EditsStoreError> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT asset_id FROM edits WHERE user_id = ?1 \
             UNION SELECT asset_id FROM edits_history WHERE user_id = ?1 \
             UNION SELECT asset_id FROM edit_snapshots WHERE user_id = ?1 \
             UNION SELECT source_asset_id FROM asset_copies WHERE user_id = ?1 AND deleted = 0",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        let sources: BTreeSet<Uuid> = rows
            .iter()
            .filter_map(|id| id.parse::<AssetKey>().ok())
            .map(|key| key.source())
            .collect();
        Ok(sources.into_iter().collect())
    }

    pub async fn prune_asset_checks(&self) -> Result<u64, EditsStoreError> {
        Ok(sqlx::query(AssertSqlSafe(format!(
            "DELETE FROM asset_checks WHERE (user_id, asset_id) NOT IN ({EDITED_SOURCES})"
        )))
        .execute(&self.pool)
        .await?
        .rows_affected())
    }

    pub async fn owned_checksums(
        &self,
        owner: Uuid,
    ) -> Result<HashMap<Uuid, String>, EditsStoreError> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT asset_id, checksum FROM asset_checks \
             WHERE user_id = ?1 AND owned = 1 AND checksum IS NOT NULL",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, checksum)| Some((id.parse().ok()?, checksum)))
            .collect())
    }

    pub async fn record_checks(
        &self,
        owner: Uuid,
        checks: &[(Uuid, AssetCheck)],
        at: DateTime<Utc>,
    ) -> Result<usize, EditsStoreError> {
        let owner = owner.to_string();
        let at = stamp(at);
        let mut marked = 0;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for (source, check) in checks {
            match check {
                AssetCheck::Present { owned, checksum } => {
                    sqlx::query(
                        "INSERT INTO asset_checks \
                         (user_id, asset_id, owned, checksum, missing_since, checked_at) \
                         VALUES (?1, ?2, ?3, ?4, NULL, ?5) \
                         ON CONFLICT (user_id, asset_id) DO UPDATE SET \
                         owned = asset_checks.owned OR excluded.owned, \
                         checksum = COALESCE(excluded.checksum, asset_checks.checksum), \
                         missing_since = NULL, checked_at = excluded.checked_at",
                    )
                    .bind(&owner)
                    .bind(source.to_string())
                    .bind(owned)
                    .bind(checksum)
                    .bind(&at)
                    .execute(&mut *tx)
                    .await?;
                }
                AssetCheck::Missing => {
                    let since: Option<String> = sqlx::query_scalar(
                        "UPDATE asset_checks \
                         SET missing_since = COALESCE(missing_since, ?3), checked_at = ?3 \
                         WHERE user_id = ?1 AND asset_id = ?2 AND owned = 1 \
                         RETURNING missing_since",
                    )
                    .bind(&owner)
                    .bind(source.to_string())
                    .bind(&at)
                    .fetch_optional(&mut *tx)
                    .await?;
                    if since.as_deref() == Some(at.as_str()) {
                        marked += 1;
                    }
                }
            }
        }
        tx.commit().await?;
        Ok(marked)
    }

    pub async fn expired_orphans(
        &self,
        owner: Uuid,
        missing_before: DateTime<Utc>,
    ) -> Result<Vec<Uuid>, EditsStoreError> {
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT asset_id FROM asset_checks WHERE user_id = ?1 AND owned = 1 \
             AND missing_since IS NOT NULL AND missing_since <= ?2 ORDER BY asset_id",
        )
        .bind(owner.to_string())
        .bind(stamp(missing_before))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().filter_map(|id| id.parse().ok()).collect())
    }

    pub async fn delete_source(
        &self,
        owner: Uuid,
        source: Uuid,
    ) -> Result<Vec<AssetKey>, EditsStoreError> {
        let owner = owner.to_string();
        let source_id = source.to_string();
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let copies: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM asset_copies WHERE user_id = ?1 AND source_asset_id = ?2",
        )
        .bind(&owner)
        .bind(&source_id)
        .fetch_all(&mut *tx)
        .await?;
        for table in ASSET_TABLES {
            sqlx::query(AssertSqlSafe(format!(
                "DELETE FROM {table} WHERE user_id = ?1 AND {SOURCE_KEYS}"
            )))
            .bind(&owner)
            .bind(&source_id)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("DELETE FROM asset_copies WHERE user_id = ?1 AND source_asset_id = ?2")
            .bind(&owner)
            .bind(&source_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let mut keys = vec![AssetKey::master(source)];
        keys.extend(copies.iter().filter_map(|id| id.parse::<AssetKey>().ok()));
        Ok(keys)
    }
}

#[cfg(test)]
mod tests;
