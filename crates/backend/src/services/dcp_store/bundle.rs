use std::collections::HashSet;
use std::path::{Path, PathBuf};

use tokio::fs;

use super::{DcpStore, DcpStoreError, blob_store};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BundleSync {
    pub imported: usize,
    pub retired: usize,
    pub restored: usize,
}

impl DcpStore {
    pub async fn sync_bundled(&self, dir: &Path) -> Result<BundleSync, DcpStoreError> {
        let mut sync = BundleSync::default();
        if !fs::try_exists(dir).await? {
            return Ok(sync);
        }
        let mut shipped = HashSet::new();
        for path in bundle_files(dir).await? {
            let bytes = fs::read(&path).await?;
            let content_hash = blob_store::content_hash(&bytes);
            match self.import(None, None, true, &bytes).await {
                Ok(_) => sync.imported += 1,
                Err(DcpStoreError::Duplicate(_)) => {}
                Err(DcpStoreError::Invalid(reason)) => {
                    tracing::warn!(
                        path = %path.display(),
                        reason,
                        "skipped invalid bundled dcp profile"
                    );
                    continue;
                }
                Err(e) => return Err(e),
            }
            shipped.insert(content_hash);
        }
        if shipped.is_empty() {
            return Ok(sync);
        }
        self.mark_retired(&shipped, &mut sync).await?;
        Ok(sync)
    }

    async fn mark_retired(
        &self,
        shipped: &HashSet<String>,
        sync: &mut BundleSync,
    ) -> Result<(), DcpStoreError> {
        let rows = sqlx::query_as::<_, (String, String, bool)>(
            "SELECT id, content_hash, retired FROM dcp_profiles WHERE bundled = 1 AND deleted = 0",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut tx = self.pool.begin().await?;
        for (id, content_hash, retired) in rows {
            let retire = !shipped.contains(&content_hash);
            if retire == retired {
                continue;
            }
            sqlx::query("UPDATE dcp_profiles SET retired = ? WHERE id = ?")
                .bind(retire)
                .bind(&id)
                .execute(&mut *tx)
                .await?;
            if retire {
                sync.retired += 1;
            } else {
                sync.restored += 1;
            }
        }
        tx.commit().await?;
        if sync.retired + sync.restored > 0 {
            self.clear_matches();
        }
        Ok(())
    }
}

async fn bundle_files(dir: &Path) -> Result<Vec<PathBuf>, DcpStoreError> {
    let mut files = Vec::new();
    let mut entries = fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("dcp") {
            files.push(path);
        }
    }
    Ok(files)
}
