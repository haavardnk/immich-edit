use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod file_list;
mod library;
mod server;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::services::import_job::{self, arrivals};
use crate::services::imports::{
    Chunk, ImportOptions, ImportRecord, ImportSummary, KnownPhoto, NewImportFile, find_known,
};
use crate::services::libraries::watching::Reason;
use crate::state::AppState;
use file_list::FileEntry;
pub use library::layout;
pub use server::server;

pub const MAX_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const MAX_NAME_CHARS: usize = 200;
const CHUNK_SHA1: &str = "x-chunk-sha1";

#[derive(Debug, Deserialize)]
pub struct CreateBody {
    #[serde(default)]
    name: String,
    files: Vec<FileEntry>,
    #[serde(default)]
    options: ImportOptions,
}

#[derive(Debug, Deserialize)]
pub struct KnownBody {
    files: Vec<FileEntry>,
}

#[derive(Debug, Deserialize)]
pub struct ChunkParams {
    offset: u64,
}

#[derive(Debug, Serialize)]
pub struct Received {
    received: u64,
}

pub async fn list(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Result<Json<Vec<ImportSummary>>, AppError> {
    Ok(Json(state.imports.store().list(ctx.owner).await?))
}

pub async fn create(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<CreateBody>,
) -> Result<(StatusCode, Json<ImportRecord>), AppError> {
    let files = file_list::validate(body.files)?;
    check_options(&state, &ctx, &body.options).await?;
    let library = match &body.options.destination {
        Some(destination) => Some(library::open(&state, &ctx, destination, &files).await?),
        None => {
            check_quota(&ctx, &files).await?;
            None
        }
    };
    let name: String = body.name.chars().take(MAX_NAME_CHARS).collect();
    let store = state.imports.store();
    let id = store
        .create(ctx.owner, &name, &files, &body.options)
        .await?;
    if let Some(root) = library
        && let Err(error) = state.imports.stage_in_library(id, &root).await
    {
        state.imports.discard(ctx.owner, id).await?;
        return Err(error.into());
    }
    import_job::start(&state, ctx.job_sign_in(), id).await?;
    Ok((StatusCode::CREATED, Json(record(&state, &ctx, id).await?)))
}

async fn check_quota(ctx: &AuthCtx, files: &[NewImportFile]) -> Result<(), AppError> {
    let bytes: i64 = files.iter().map(|file| file.size).sum();
    match ctx.immich.quota().await {
        Ok(quota) if !quota.has_room_for(bytes.max(0) as u64) => Err(AppError::QuotaFull),
        Ok(_) => Ok(()),
        Err(error) => {
            tracing::warn!(%error, "import without a quota check");
            Ok(())
        }
    }
}

async fn check_options(
    state: &AppState,
    ctx: &AuthCtx,
    options: &ImportOptions,
) -> Result<(), AppError> {
    options.check().map_err(AppError::BadRequest)?;
    if let Some(preset) = options.preset {
        let found = state.edits.get_preset(ctx.owner, preset.id).await?;
        found.ok_or_else(|| AppError::BadRequest("preset not found".into()))?;
    }
    Ok(())
}

async fn record(state: &AppState, ctx: &AuthCtx, id: Uuid) -> Result<ImportRecord, AppError> {
    let record = state.imports.store().get(ctx.owner, id).await?;
    record.ok_or(AppError::NotFound)
}

pub async fn known(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<KnownBody>,
) -> Result<Json<Vec<Option<KnownPhoto>>>, AppError> {
    let files = file_list::card_files(body.files)?;
    let store = state.imports.store();
    Ok(Json(
        find_known(&ctx.immich, store, &state.libraries, ctx.owner, &files).await?,
    ))
}

pub async fn resume(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRecord>, AppError> {
    let job = record(&state, &ctx, id).await?.summary.job_id;
    let job = job.and_then(|job| job.parse().ok());
    import_job::resume(&state, ctx.job_sign_in(), id, job).await?;
    Ok(Json(record(&state, &ctx, id).await?))
}

pub async fn get(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRecord>, AppError> {
    let record = record(&state, &ctx, id).await?;
    if record.summary.waiting > 0 {
        arrivals::watch(&state, ctx.immich.clone(), (&ctx).into(), Reason::Visit);
    }
    Ok(Json(record))
}

pub async fn append(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path((id, position)): Path<(Uuid, i64)>,
    Query(params): Query<ChunkParams>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Result<Json<Received>, AppError> {
    let chunk = Chunk {
        offset: params.offset,
        sha1: chunk_sha1(&headers)?,
        bytes,
    };
    let received = state.imports.append(ctx.owner, id, position, chunk).await?;
    Ok(Json(Received { received }))
}

pub async fn finish(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRecord>, AppError> {
    let record = state.imports.finish(ctx.owner, id).await?;
    arrivals::watch(&state, ctx.immich.clone(), (&ctx).into(), Reason::News);
    record.map(Json).ok_or(AppError::NotFound)
}

pub async fn discard(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let summary = record(&state, &ctx, id).await?.summary;
    let copying = summary.finished_at.is_none() && summary.sent < summary.total;
    if let Some(job) = summary.job_id.and_then(|job| job.parse().ok())
        && (copying || summary.staged > 0)
    {
        state.jobs.cancel_job(job).await?;
    }
    state.imports.discard(ctx.owner, id).await?;
    if summary.library_root.is_some() {
        arrivals::watch(&state, ctx.immich.clone(), (&ctx).into(), Reason::News);
    }
    Ok(StatusCode::NO_CONTENT)
}

fn chunk_sha1(headers: &HeaderMap) -> Result<[u8; 20], AppError> {
    let mut sha1 = [0; 20];
    headers
        .get(CHUNK_SHA1)
        .and_then(|value| hex::decode_to_slice(value.as_bytes(), &mut sha1).ok())
        .ok_or_else(|| AppError::BadRequest(format!("{CHUNK_SHA1} must be a hex SHA-1")))?;
    Ok(sha1)
}
