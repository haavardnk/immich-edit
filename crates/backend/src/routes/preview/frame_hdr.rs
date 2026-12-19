use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName};
use raw_pipeline::edits::HdrEdits;
use raw_pipeline::frame::RenderOptions;
use raw_pipeline::hdr::SourceHdrInfo;
use serde::{Deserialize, Serialize};

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::routes::headers;
use crate::services::render::RenderIdentity;
use crate::state::AppState;

const FRAME_HDR_HEADER: &str = "x-hdr";

#[derive(Debug, Deserialize)]
pub struct FrameHdrQuery {
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub clip: bool,
}

#[derive(Debug, Serialize)]
pub struct FrameHdr {
    source: Option<SourceHdrInfo>,
    enabled: bool,
    headroom_stops: f64,
    frame: bool,
}

fn frame_hdr(edits: &HdrEdits, source: Option<SourceHdrInfo>, frame: bool) -> Option<FrameHdr> {
    let resolved = edits.resolve(source);
    (source.is_some() || resolved.enabled || frame).then_some(FrameHdr {
        source,
        enabled: resolved.enabled,
        headroom_stops: resolved.headroom_stops,
        frame,
    })
}

pub(super) fn attach(
    headers_out: &mut HeaderMap,
    edits: &HdrEdits,
    source: Option<SourceHdrInfo>,
    frame: bool,
) -> Result<(), AppError> {
    let Some(hdr) = frame_hdr(edits, source, frame) else {
        return Ok(());
    };
    let value =
        serde_json::to_string(&hdr).map_err(|e| AppError::internal("frame hdr header", &e))?;
    headers_out.insert(
        HeaderName::from_static(FRAME_HDR_HEADER),
        headers::header_value(&value)?,
    );
    Ok(())
}

pub async fn get_frame_hdr(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
    Query(q): Query<FrameHdrQuery>,
) -> Result<Json<Option<FrameHdr>>, AppError> {
    let edits = state.edits.get_edits_or_default(ctx.owner, id).await?;
    let frame = state
        .render
        .frame(RenderIdentity::from(&ctx), &ctx.immich, id.source())
        .await?;
    let source = frame.meta.source_hdr.as_ref();
    let asked = RenderOptions {
        hdr: q.hdr && !q.clip,
        ..Default::default()
    };
    let gain = raw_pipeline::hdr::wants_gain(&edits, &asked, source);
    Ok(Json(frame_hdr(&edits.hdr, source.map(|s| s.info()), gain)))
}

#[cfg(test)]
mod tests;
