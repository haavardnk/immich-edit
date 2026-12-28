use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use futures_util::future::join_all;
use serde::Serialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::admin::require_fresh_admin;
use crate::routes::auth::{AdminCtx, AuthCtx};
use crate::services::libraries::{ExternalLibrary, PathStatus};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct LibraryList {
    listed: bool,
    libraries: Vec<CheckedLibrary>,
}

#[derive(Debug, Serialize)]
struct CheckedLibrary {
    id: Uuid,
    name: String,
    owner: String,
    mine: bool,
    paths: Vec<CheckedPath>,
}

#[derive(Debug, Serialize)]
struct CheckedPath {
    path: String,
    #[serde(flatten)]
    status: PathStatus,
}

pub async fn check(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Result<Json<LibraryList>, AppError> {
    let listed = ctx.is_admin && refreshed(&state, &ctx).await;
    let mut libraries = state.libraries.store().list().await?;
    libraries.retain(|library| ctx.is_admin || library.owner_id == ctx.owner);
    let checked = libraries
        .into_iter()
        .map(|library| check_one(&state, &ctx, library));
    Ok(Json(LibraryList {
        listed,
        libraries: join_all(checked).await,
    }))
}

pub async fn confirm(
    State(state): State<AppState>,
    admin: AdminCtx,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    require_fresh_admin(&admin).await?;
    if state.libraries.store().confirm(id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

async fn refreshed(state: &AppState, ctx: &AuthCtx) -> bool {
    match state.libraries.refresh(&ctx.immich).await {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "read external libraries from immich");
            false
        }
    }
}

async fn check_one(
    state: &AppState,
    ctx: &AuthCtx,
    mut library: ExternalLibrary,
) -> CheckedLibrary {
    let mine = library.owner_id == ctx.owner;
    if mine && let Err(error) = state.libraries.sample(&ctx.immich, &mut library).await {
        tracing::warn!(%error, library = %library.id, "find known photos of a library");
    }
    let statuses = state.libraries.check(&library).await;
    CheckedLibrary {
        id: library.id,
        name: library.name,
        owner: library.owner_name,
        mine,
        paths: library
            .paths
            .into_iter()
            .zip(statuses)
            .map(|(path, status)| CheckedPath { path, status })
            .collect(),
    }
}
