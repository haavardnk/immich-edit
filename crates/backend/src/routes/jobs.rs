use axum::Json;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::response::sse::{Event, KeepAlive, Sse};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;
use tokio_stream::{Stream, StreamExt};
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::routes::headers;
use crate::services::apply_preset::APPLY_PRESET_KIND;
use crate::services::export::{
    DOWNLOAD_ZIP_KIND, EXPORT_JOB_KIND, ExportVariants, build_zip_archive, cleanup_zip_job,
    confirm_zip_archive, discard_zip_archive, expand_items, pins_edits,
};
use crate::services::import_job::arrivals;
use crate::services::job_store::{
    JobItemRecord, JobItemStatus, JobRecord, JobStatus, JobStore, NewJob,
};
use crate::services::libraries::watching::Reason;
use crate::services::paste_edits::PASTE_EDITS_KIND;
use crate::services::reset_edits::RESET_EDITS_KIND;
use crate::state::AppState;

const KNOWN_JOB_KINDS: &[&str] = &[
    EXPORT_JOB_KIND,
    DOWNLOAD_ZIP_KIND,
    APPLY_PRESET_KIND,
    PASTE_EDITS_KIND,
    RESET_EDITS_KIND,
];
const MAX_ITEMS: usize = 10_000;
const LIST_LIMIT: i64 = 100;

#[derive(Debug, Deserialize)]
pub struct CreateJobBody {
    pub kind: String,
    #[serde(default)]
    pub params: serde_json::Value,
    #[serde(default)]
    pub asset_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct JobDetail {
    pub job: JobRecord,
    pub items: Vec<JobItemRecord>,
}

pub async fn list(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Result<Json<Vec<JobRecord>>, AppError> {
    arrivals::watch(&state, ctx.immich.clone(), (&ctx).into(), Reason::Visit);
    let jobs = state.jobs.list_jobs(ctx.owner, LIST_LIMIT).await?;
    Ok(Json(jobs))
}

pub async fn create(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<CreateJobBody>,
) -> Result<Json<JobRecord>, AppError> {
    let kind = body.kind.trim();
    if !KNOWN_JOB_KINDS.contains(&kind) {
        return Err(AppError::BadRequest(format!("unknown job kind: {kind}")));
    }
    let asset_ids = body.asset_ids;
    if asset_ids.is_empty() {
        return Err(AppError::BadRequest("no matching assets".into()));
    }
    let variants = ExportVariants::for_job(kind, &body.params)?;
    let per_asset = variants.as_ref().map_or(1, ExportVariants::count);
    if asset_ids.len().saturating_mul(per_asset) > MAX_ITEMS {
        return Err(AppError::BadRequest("too many items".into()));
    }
    if let Some(variants) = &variants {
        variants.validate(kind, &ctx.immich, &asset_ids).await?;
    }
    let items = expand_items(asset_ids, per_asset);
    let job = state
        .jobs
        .create_job(NewJob {
            owner: ctx.owner,
            server_epoch: ctx.server_epoch,
            auth_session_id: ctx.session_id,
            kind,
            target: &serde_json::Value::Null,
            params: &body.params,
            items: &items,
            cred: ctx.cred.as_slice(),
            auth_kind: ctx.auth_kind,
            pin_edits: pins_edits(kind),
            items_wait: false,
        })
        .await?;
    Ok(Json(job))
}

async fn owned_job(state: &AppState, ctx: &AuthCtx, id: Uuid) -> Result<JobRecord, AppError> {
    let job = state.jobs.get_job(id).await?.ok_or(AppError::NotFound)?;
    if job.user_id != ctx.owner {
        return Err(AppError::NotFound);
    }
    Ok(job)
}

pub async fn get(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<JobDetail>, AppError> {
    let job = owned_job(&state, &ctx, id).await?;
    let items = state.jobs.list_items(id).await?;
    Ok(Json(JobDetail { job, items }))
}

pub async fn cancel(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    owned_job(&state, &ctx, id).await?;
    if state.jobs.cancel_job(id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

fn retry_blocker(job: &JobRecord, server_epoch: i64) -> Option<&'static str> {
    match job.status {
        JobStatus::Pending | JobStatus::Running => return Some("job is still running"),
        JobStatus::Cancelled => return Some("job was cancelled"),
        JobStatus::Completed | JobStatus::Failed => {}
    }
    if job.server_epoch != server_epoch {
        return Some("job belongs to a previous server");
    }
    (job.failed == 0).then_some("job has no failed items")
}

pub async fn retry(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<JobRecord>, AppError> {
    let job = owned_job(&state, &ctx, id).await?;
    if let Some(reason) = retry_blocker(&job, ctx.server_epoch) {
        return Err(AppError::Conflict(reason.into()));
    }
    if let Some(variants) = ExportVariants::for_job(&job.kind, &job.params)? {
        let failed: Vec<JobItemRecord> = state
            .jobs
            .list_items(id)
            .await?
            .into_iter()
            .filter(|item| item.status == JobItemStatus::Failed)
            .collect();
        variants
            .validate_items(&job.kind, &ctx.immich, &failed)
            .await?;
    }
    let retried = state
        .jobs
        .retry_failed(id, ctx.session_id, ctx.cred.as_slice(), ctx.auth_kind)
        .await?
        .ok_or_else(|| AppError::Conflict("job is not retryable".into()))?;
    if retried.kind == DOWNLOAD_ZIP_KIND {
        discard_zip_archive(&state, ctx.server_epoch, ctx.owner, id).await;
    }
    Ok(Json(retried))
}

pub async fn clear(State(state): State<AppState>, ctx: AuthCtx) -> Result<StatusCode, AppError> {
    let cleared = state.jobs.clear_finished(ctx.owner).await?;
    for (id, kind) in cleared {
        if kind == DOWNLOAD_ZIP_KIND {
            cleanup_zip_job(&state, ctx.server_epoch, ctx.owner, id).await;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn download(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let job = owned_job(&state, &ctx, id).await?;
    if job.kind != DOWNLOAD_ZIP_KIND {
        return Err(AppError::NotFound);
    }
    if job.status != JobStatus::Completed {
        return Err(AppError::BadRequest("job not complete".into()));
    }
    let archive = build_zip_archive(&state, ctx.server_epoch, ctx.owner, id).await?;
    let file = tokio::fs::File::open(&archive)
        .await
        .map_err(|e| AppError::internal("open zip archive", &e))?;
    confirm_zip_archive(&state, ctx.server_epoch, ctx.owner, &job).await?;
    let body = Body::from_stream(ReaderStream::new(file));
    let short: String = id.to_string().chars().take(8).collect();
    let mut resp = Response::new(body);
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/zip"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        headers::attachment(&format!("immich-edit-{short}.zip"))?,
    );
    Ok(resp)
}

pub async fn events(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Sse<impl Stream<Item = Result<Event, !>>>, AppError> {
    let rx = state.jobs.subscribe();
    let job = owned_job(&state, &ctx, id).await?;
    let snapshot = tokio_stream::once(Ok(job_event(&job)));
    let updates = job_updates(state.jobs.clone(), rx, id, ctx.owner);
    Ok(Sse::new(snapshot.chain(updates)).keep_alive(KeepAlive::default()))
}

fn job_updates(
    jobs: JobStore,
    rx: broadcast::Receiver<JobRecord>,
    id: Uuid,
    owner: Uuid,
) -> impl Stream<Item = Result<Event, !>> {
    BroadcastStream::new(rx)
        .then(move |res| {
            let jobs = jobs.clone();
            async move {
                match res {
                    Ok(rec) => Some(rec),
                    Err(BroadcastStreamRecvError::Lagged(skipped)) => {
                        tracing::warn!(job_id = %id, skipped, "job event stream lagged");
                        reload_job(&jobs, id).await
                    }
                }
            }
        })
        .filter_map(move |rec| {
            rec.filter(|rec| rec.id == id && rec.user_id == owner)
                .map(|rec| Ok(job_event(&rec)))
        })
}

async fn reload_job(jobs: &JobStore, id: Uuid) -> Option<JobRecord> {
    match jobs.get_job(id).await {
        Ok(job) => job,
        Err(error) => {
            tracing::warn!(job_id = %id, %error, "reload lagged job");
            None
        }
    }
}

fn job_event(job: &JobRecord) -> Event {
    let data = serde_json::to_string(job).unwrap_or_else(|error| {
        tracing::error!(job_id = %job.id, %error, "serialize job event");
        "{}".into()
    });
    Event::default().event("job").data(data)
}
