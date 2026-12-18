use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::routes::asset_ids::unique_sources;
use crate::routes::auth::AuthCtx;
use crate::services::membership::{Albums, MembershipCache, Reader, Source, Tags};
use crate::state::AppState;

const MAX_ASSETS: usize = 100;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MembershipBody {
    ids: Vec<AssetKey>,
}

async fn answer<S: Source>(
    cache: &MembershipCache<S>,
    ctx: &AuthCtx,
    body: MembershipBody,
) -> Result<Json<BTreeMap<Uuid, S::Value>>, AppError> {
    let assets = unique_sources(&body.ids, MAX_ASSETS)?;
    Ok(Json(cache.of(reader(ctx), assets).await?))
}

pub async fn albums(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<MembershipBody>,
) -> Result<Json<BTreeMap<Uuid, <Albums as Source>::Value>>, AppError> {
    answer(state.search_caches.album_membership(), &ctx, body).await
}

pub async fn tags(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<MembershipBody>,
) -> Result<Json<BTreeMap<Uuid, <Tags as Source>::Value>>, AppError> {
    let cache = state.search_caches.tag_membership();
    let caps = state.capabilities.get(ctx.server_epoch, &ctx.immich).await;
    if !caps.tag_asset_search {
        return answer(cache, &ctx, body).await;
    }
    Ok(Json(
        cache
            .of_all(reader(&ctx), unique_sources(&body.ids, MAX_ASSETS)?)
            .await?,
    ))
}

fn reader(ctx: &AuthCtx) -> Reader<'_> {
    Reader {
        immich: &ctx.immich,
        server_epoch: ctx.server_epoch,
        owner: ctx.owner,
    }
}
