use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Deserialize;

use crate::error::AppError;
use crate::routes::auth::AdminCtx;
use crate::routes::immutable_bytes;
use crate::services::dcp_store::DcpMeta;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ImportParams {
    pub name: Option<String>,
    pub camera: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MatchParams {
    pub model: String,
    pub make: Option<String>,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<DcpMeta>>, AppError> {
    let profiles = state.dcp.list().await?;
    Ok(Json(profiles))
}

pub async fn match_camera(
    State(state): State<AppState>,
    Query(params): Query<MatchParams>,
) -> Result<Json<Option<DcpMeta>>, AppError> {
    Ok(Json(
        state
            .dcp
            .match_exif(params.make.as_deref(), &params.model)
            .await?,
    ))
}

pub async fn fitting(
    State(state): State<AppState>,
    Query(params): Query<MatchParams>,
) -> Result<Json<Vec<String>>, AppError> {
    Ok(Json(
        state
            .dcp
            .fitting_exif(params.make.as_deref(), &params.model)
            .await?,
    ))
}

pub async fn raw(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, AppError> {
    let bytes = state.dcp.source_bytes(&id).await?;
    Ok(immutable_bytes(bytes, "application/octet-stream"))
}

pub async fn import(
    State(state): State<AppState>,
    _admin: AdminCtx,
    Query(params): Query<ImportParams>,
    body: Bytes,
) -> Result<(StatusCode, Json<DcpMeta>), AppError> {
    let meta = state
        .dcp
        .import(
            params.name.as_deref(),
            params.camera.as_deref(),
            false,
            &body,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(meta)))
}

pub async fn delete(
    State(state): State<AppState>,
    _admin: AdminCtx,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    state.dcp.soft_delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}
