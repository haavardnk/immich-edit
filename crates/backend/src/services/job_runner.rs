use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Semaphore, watch};
use tracing::Instrument;

use crate::services::job_store::{JobItemRecord, JobLane, JobRecord, JobStore};
use crate::telemetry::ErrorChain;

const IMPORT_SLOTS: usize = 2;

pub type ItemOutcome = Result<serde_json::Value, JobItemError>;

#[derive(Debug, thiserror::Error)]
pub enum JobItemError {
    #[error("{0}")]
    Failed(String),
    #[error("signed out of Immich")]
    SignedOut,
    #[error("waiting for Immich")]
    Later,
}

impl JobItemError {
    pub fn msg(message: impl Into<String>) -> Self {
        Self::Failed(message.into())
    }
}

macro_rules! item_error_from {
    ($($ty:path),+ $(,)?) => {
        $(impl From<$ty> for JobItemError {
            fn from(err: $ty) -> Self {
                Self::Failed(ErrorChain(&err).to_string())
            }
        })+
    };
}

item_error_from!(
    crate::error::AppError,
    crate::immich::ImmichError,
    crate::services::edits_store::EditsStoreError,
    crate::services::instance_store::InstanceStoreError,
    crate::services::job_store::JobStoreError,
    serde_json::Error,
    std::io::Error,
    url::ParseError,
);

pub trait JobExecutor: Send + Sync + 'static {
    fn execute(
        &self,
        job: JobRecord,
        item: JobItemRecord,
    ) -> Pin<Box<dyn Future<Output = ItemOutcome> + Send>>;
}

pub struct UnsupportedExecutor;

impl JobExecutor for UnsupportedExecutor {
    fn execute(
        &self,
        job: JobRecord,
        _item: JobItemRecord,
    ) -> Pin<Box<dyn Future<Output = ItemOutcome> + Send>> {
        Box::pin(async move {
            Err(JobItemError::msg(format!(
                "unsupported job kind: {}",
                job.kind
            )))
        })
    }
}

pub struct JobRunner {
    store: JobStore,
    executor: Arc<dyn JobExecutor>,
    concurrency: usize,
}

impl JobRunner {
    pub fn new(store: JobStore, executor: Arc<dyn JobExecutor>, concurrency: usize) -> Self {
        Self {
            store,
            executor,
            concurrency: concurrency.max(1),
        }
    }

    pub async fn run(self, shutdown: watch::Receiver<bool>) {
        if let Err(err) = self.store.requeue_running().await {
            tracing::error!(error = %err, "job runner failed to requeue running items");
        }
        tokio::join!(
            self.run_lane(JobLane::Render, self.concurrency, shutdown.clone()),
            self.run_lane(JobLane::Import, IMPORT_SLOTS, shutdown),
        );
        tracing::info!("job runner stopped");
    }

    async fn run_lane(&self, lane: JobLane, slots: usize, mut shutdown: watch::Receiver<bool>) {
        let sem = Arc::new(Semaphore::new(slots));
        loop {
            if *shutdown.borrow() {
                break;
            }
            let permit = tokio::select! {
                Ok(permit) = sem.clone().acquire_owned() => permit,
                _ = shutdown.changed() => break,
            };
            match self.store.claim_next_item(lane).await {
                Ok(Some(item)) => {
                    let job = match self.store.get_job(item.job_id).await {
                        Ok(Some(job)) => job,
                        Ok(None) => {
                            drop(permit);
                            continue;
                        }
                        Err(err) => {
                            tracing::error!(error = %err, "job runner failed to load job");
                            drop(permit);
                            continue;
                        }
                    };
                    let store = self.store.clone();
                    let executor = self.executor.clone();
                    let span = tracing::error_span!(
                        "job",
                        job_id = %job.id,
                        kind = job.kind.as_str(),
                        item_id = %item.id,
                        asset = item.asset_id.as_str(),
                        owner = %job.user_id,
                    );
                    tokio::spawn(
                        async move {
                            let item_id = item.id;
                            let session = job.auth_session_id.clone();
                            let outcome = executor.execute(job, item).await;
                            let res = match outcome {
                                Ok(value) => store.complete_item(item_id, &value).await,
                                Err(JobItemError::Later) => store.postpone_item(item_id).await,
                                Err(JobItemError::SignedOut) => {
                                    store.pause_item(item_id, session.as_deref()).await
                                }
                                Err(error) => {
                                    tracing::warn!(error = %ErrorChain(&error), "job item failed");
                                    store.fail_item(item_id, &error.to_string()).await
                                }
                            };
                            if let Err(err) = res {
                                tracing::error!(error = %ErrorChain(&err), "job runner failed to record item result");
                            }
                            drop(permit);
                        }
                        .instrument(span),
                    );
                }
                Ok(None) => {
                    drop(permit);
                    tokio::select! {
                        _ = shutdown.changed() => {}
                        _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                    }
                }
                Err(err) => {
                    tracing::error!(error = %err, "job runner claim failed");
                    drop(permit);
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::job_store::tests::{create_kind, store};
    use crate::services::job_store::{IMPORT_JOB_KIND, JobStatus};
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingExecutor {
        runs: Arc<AtomicUsize>,
    }

    impl JobExecutor for CountingExecutor {
        fn execute(
            &self,
            job: JobRecord,
            item: JobItemRecord,
        ) -> Pin<Box<dyn Future<Output = ItemOutcome> + Send>> {
            let runs = self.runs.clone();
            Box::pin(async move {
                if job.kind == IMPORT_JOB_KIND {
                    std::future::pending::<()>().await;
                }
                runs.fetch_add(1, Ordering::SeqCst);
                if item.asset_id == "bad" {
                    Err(JobItemError::msg("boom"))
                } else {
                    Ok(json!({"asset": item.asset_id}))
                }
            })
        }
    }

    async fn settled(store: &JobStore, id: uuid::Uuid) -> JobRecord {
        for _ in 0..250 {
            let job = store.get_job(id).await.unwrap().unwrap();
            if job.completed + job.failed == job.total {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("job {id} never settled");
    }

    #[tokio::test]
    async fn a_stuck_import_holds_up_neither_exports_nor_a_stop() {
        let store = store().await;
        let runs = Arc::new(AtomicUsize::new(0));
        let executor = Arc::new(CountingExecutor { runs: runs.clone() });
        let import = create_kind(&store, IMPORT_JOB_KIND, &["1", "2", "3"]).await;
        let export = create_kind(&store, "test", &["ok", "bad"]).await;

        let (tx, rx) = watch::channel(false);
        let runner = JobRunner::new(store.clone(), executor, 1);
        let handle = tokio::spawn(runner.run(rx));
        let done = settled(&store, export.id).await;

        assert_eq!((done.completed, done.failed), (1, 1));
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        let import = store.get_job(import.id).await.unwrap().unwrap();
        assert_eq!(import.status, JobStatus::Running);
        tx.send(true).unwrap();
        let stopped = tokio::time::timeout(Duration::from_secs(5), handle).await;
        stopped.expect("the runner stops with a full lane").unwrap();
    }
}
