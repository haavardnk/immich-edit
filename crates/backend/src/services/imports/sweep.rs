use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, Utc};
use tokio::sync::watch;

use super::{ImportStaging, StagingError};
use crate::services::cleanup::warn_unless_missing;

const IDLE_DAYS: i64 = 14;
const FIRST_RUN: StdDuration = StdDuration::from_secs(10 * 60);
const PERIOD: StdDuration = StdDuration::from_secs(24 * 3600);

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SweepReport {
    pub partials: usize,
    pub imports: usize,
}

pub fn spawn(staging: ImportStaging, mut shutdown: watch::Receiver<bool>) {
    tokio::spawn(async move {
        let start = tokio::time::Instant::now() + FIRST_RUN;
        let mut interval = tokio::time::interval_at(start, PERIOD);
        loop {
            tokio::select! {
                _ = interval.tick() => match staging.sweep(Utc::now()).await {
                    Ok(report) if report != SweepReport::default() => tracing::info!(
                        partials = report.partials,
                        imports = report.imports,
                        "swept idle import staging"
                    ),
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "import staging sweep failed"),
                },
                _ = shutdown.changed() => break,
            }
        }
    });
}

impl ImportStaging {
    pub async fn sweep(&self, now: DateTime<Utc>) -> Result<SweepReport, StagingError> {
        let cutoff = now - Duration::days(IDLE_DAYS);
        let store = self.store();
        let mut report = SweepReport::default();
        for file in store.stale_partials(&cutoff.to_rfc3339()).await? {
            let _file_lock = self.lock_file(file.import, file.position).await;
            if !store.restart(file.import, file.position, cutoff).await? {
                continue;
            }
            self.hashes().forget(file.import, file.position);
            let path = self
                .dir(file.owner, file.import)
                .await?
                .file(file.position)?;
            warn_unless_missing(std::fs::remove_file(&path), &path);
            report.partials += 1;
        }
        for (owner, import) in store.delete_idle(&cutoff.to_rfc3339()).await? {
            self.remove_folder(import, self.import_dir(owner, import)?)
                .await?;
            report.imports += 1;
        }
        self.clear_libraries().await?;
        for folder in self.folders_without_import(None).await? {
            if std::fs::remove_dir(&folder.path).is_err() {
                tracing::warn!(path = %folder.path.display(), "kept imported files the database does not know");
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
