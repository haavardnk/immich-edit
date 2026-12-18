use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::immich::dto::TagSummary;
use crate::routes::auth::AuthCtx;
use crate::routes::search::searcher;
use crate::state::AppState;

mod assets;
mod manage;

pub use assets::{tag_assets, untag_assets};
pub use manage::{create, delete, update};

pub async fn list(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Result<Json<Vec<TagSummary>>, AppError> {
    let mut tags = ctx.immich.list_tags().await?;
    let ids: Vec<Uuid> = tags.iter().map(|t| t.id).collect();
    let searcher = searcher(&state, &ctx).await;
    let counts = state
        .tag_counts
        .counts_for(ctx.owner, ctx.server_epoch, &searcher, &ids)
        .await;
    for tag in &mut tags {
        tag.asset_count = counts.get(&tag.id).copied();
    }
    Ok(Json(tags))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpsertTagsBody {
    tags: Vec<String>,
}

pub async fn upsert(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<UpsertTagsBody>,
) -> Result<Json<Vec<TagSummary>>, AppError> {
    let values: Vec<&str> = body.tags.iter().map(|value| value.trim()).collect();
    if values.is_empty() || values.iter().any(|value| value.is_empty()) {
        return Err(AppError::BadRequest("tag values required".into()));
    }
    let tags = ctx.immich.upsert_tags(&values).await?;
    state
        .tag_counts
        .clear_tenant(ctx.owner, ctx.server_epoch)
        .await;
    Ok(Json(tags))
}
