use axum::Json;
use axum::extract::State;
use serde::Serialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HdrFiles {
    pub ids: Vec<Uuid>,
    pub scanning: bool,
}

pub async fn list(State(state): State<AppState>, ctx: AuthCtx) -> Result<Json<HdrFiles>, AppError> {
    let scanning = state
        .hdr_scan
        .kick(state.edits.clone(), ctx.owner, ctx.immich.clone());
    let mut ids: Vec<Uuid> = state
        .edits
        .hdr_sources(ctx.owner)
        .await?
        .into_iter()
        .collect();
    ids.sort_unstable();
    Ok(Json(HdrFiles { ids, scanning }))
}
