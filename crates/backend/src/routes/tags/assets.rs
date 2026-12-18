use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::immich::dto::BulkIdResponse;
use crate::routes::asset_ids::unique_sources;
use crate::routes::auth::AuthCtx;
use crate::state::AppState;

const MAX_ASSETS: usize = 1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagAssetsBody {
    ids: Vec<AssetKey>,
}

#[derive(Debug, Serialize)]
pub struct TagAssetResult {
    id: AssetKey,
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

pub async fn tag_assets(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(tag_id): Path<Uuid>,
    Json(body): Json<TagAssetsBody>,
) -> Result<Json<Vec<TagAssetResult>>, AppError> {
    set_tag(&state, &ctx, tag_id, body, true).await
}

pub async fn untag_assets(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(tag_id): Path<Uuid>,
    Json(body): Json<TagAssetsBody>,
) -> Result<Json<Vec<TagAssetResult>>, AppError> {
    set_tag(&state, &ctx, tag_id, body, false).await
}

async fn set_tag(
    state: &AppState,
    ctx: &AuthCtx,
    tag_id: Uuid,
    body: TagAssetsBody,
    attach: bool,
) -> Result<Json<Vec<TagAssetResult>>, AppError> {
    let sources = unique_sources(&body.ids, MAX_ASSETS)?;
    let resp = ctx.immich.set_assets_tag(tag_id, &sources, attach).await?;
    state
        .tag_counts
        .invalidate(ctx.owner, ctx.server_epoch, tag_id)
        .await;
    state.search_caches.membership_changed();
    let idempotent = if attach { "duplicate" } else { "not_found" };
    Ok(Json(results(&body.ids, &resp, idempotent)))
}

fn results(ids: &[AssetKey], resp: &[BulkIdResponse], idempotent: &str) -> Vec<TagAssetResult> {
    let refusals: HashMap<Uuid, Option<String>> = resp
        .iter()
        .filter(|r| !r.success && r.error.as_deref() != Some(idempotent))
        .map(|r| {
            (
                r.id,
                r.error.as_ref().map(|reason| reason.replace('_', " ")),
            )
        })
        .collect();
    ids.iter()
        .map(|&id| match refusals.get(&id.source()) {
            None => TagAssetResult {
                id,
                success: true,
                error: None,
            },
            Some(reason) => {
                let reason = reason.clone().unwrap_or_else(|| "unknown".into());
                tracing::warn!(target: "app::error", asset = %id, %reason, "immich refused the tag change");
                TagAssetResult {
                    id,
                    success: false,
                    error: Some(reason),
                }
            }
        })
        .collect()
}
