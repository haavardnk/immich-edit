use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use raw_pipeline::frame::RawFrame;
use serde::{Deserialize, Serialize};

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::lens_profile::{self, LensChoice, LensProfileMatch};
use crate::routes::auth::AuthCtx;
use crate::services::render::RenderIdentity;
use crate::state::AppState;

#[derive(Serialize)]
pub struct LensProfileResponse {
    #[serde(flatten)]
    profile: LensProfileMatch,
    auto: bool,
}

#[derive(Deserialize)]
pub struct LensProfileQuery {
    lens: Option<String>,
}

pub async fn get_lens_profile(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
    Query(query): Query<LensProfileQuery>,
) -> Result<Json<LensProfileResponse>, AppError> {
    let (capture, frame) = capture(&state, &ctx, id).await?;
    let profile = lens_profile::lookup(&capture, query.lens.as_deref());
    let embedded = frame.is_some_and(|frame| frame.embedded_lens.is_corrected());
    Ok(Json(LensProfileResponse {
        profile,
        auto: state.render.lens_auto() && !embedded,
    }))
}

pub async fn get_lens_profiles(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
) -> Result<Json<Vec<LensChoice>>, AppError> {
    let (capture, _) = capture(&state, &ctx, id).await?;
    Ok(Json(lens_profile::choices(&capture)))
}

async fn capture(
    state: &AppState,
    ctx: &AuthCtx,
    id: AssetKey,
) -> Result<(lens_profiles::Capture, Option<Arc<RawFrame>>), AppError> {
    let asset = ctx.immich.asset(id.source()).await?;
    let frame = if asset.asset_type == "IMAGE" {
        state
            .render
            .frame(RenderIdentity::from(ctx), &ctx.immich, id.source())
            .await
            .ok()
    } else {
        None
    };
    let raw = frame.as_deref().and_then(lens_profile::raw_shot);
    Ok((
        lens_profile::capture(asset.exif_info.as_ref(), raw.as_ref()),
        frame,
    ))
}
