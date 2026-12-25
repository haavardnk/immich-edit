use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

mod file_list;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::services::imports::{Chunk, ImportRecord, ImportSummary};
use crate::state::AppState;
use file_list::FileEntry;

pub const MAX_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const CHUNK_SHA1: &str = "x-chunk-sha1";

#[derive(Debug, Deserialize)]
pub struct CreateBody {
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
    let record = state.imports.store().create(ctx.owner, &files).await?;
    Ok((StatusCode::CREATED, Json(record)))
}

pub async fn get(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<Json<ImportRecord>, AppError> {
    let record = state.imports.store().get(ctx.owner, id).await?;
    record.map(Json).ok_or(AppError::NotFound)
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
    record.map(Json).ok_or(AppError::NotFound)
}

pub async fn discard(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    if state.imports.discard(ctx.owner, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

fn chunk_sha1(headers: &HeaderMap) -> Result<[u8; 20], AppError> {
    let mut sha1 = [0; 20];
    headers
        .get(CHUNK_SHA1)
        .and_then(|value| hex::decode_to_slice(value.as_bytes(), &mut sha1).ok())
        .ok_or_else(|| AppError::BadRequest(format!("{CHUNK_SHA1} must be a hex SHA-1")))?;
    Ok(sha1)
}
