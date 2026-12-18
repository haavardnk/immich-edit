use std::mem::DropGuard;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use raw_pipeline::edits::{CropRect, Edits};
use raw_pipeline::frame::{OutputColorSpace, PreviewMode};
use raw_pipeline::timing::StageTiming;
use serde::Deserialize;
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::routes::headers::{self, attach_validators, etag_matches};
use crate::services::preview_meta::PreviewMeta;
use crate::services::preview_scopes::ScopeKind;
use crate::services::render::{RenderError, RenderIdentity, TimedRender};
use crate::services::render_queue::{RenderKey, RenderLane, cancel_on_drop};
use crate::state::AppState;

mod frame_hdr;

pub use frame_hdr::get_frame_hdr;

const META_HEADER: &str = "x-preview-meta-id";
const SERVER_TIMING_HEADER: &str = "server-timing";
const MASK_PREVIEW_MAX_EDGE: u32 = 1400;
const PERSISTED_JPEG_QUALITY: u8 = 95;
const LIVE_JPEG_QUALITY: u8 = 90;

#[derive(Debug, Deserialize)]
pub struct PreviewQuery {
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(default)]
    pub clip: bool,
    #[serde(default)]
    pub hdr: bool,
}

#[derive(Debug, Deserialize)]
pub struct LivePreviewBody {
    pub max_edge: Option<u32>,
    #[serde(default)]
    pub edits: Edits,
    #[serde(default)]
    pub preview_mode: PreviewMode,
    #[serde(default)]
    pub output_color_space: OutputColorSpace,
    #[serde(default)]
    pub proof_color_space: Option<OutputColorSpace>,
    #[serde(default)]
    pub gamut_warn: bool,
    #[serde(default)]
    pub clip_warn: bool,
    #[serde(default)]
    pub lane: RenderLane,
    #[serde(default)]
    pub roi: Option<[f32; 4]>,
    #[serde(default)]
    pub scopes: bool,
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub hdr_range: bool,
}

pub async fn get_preview(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
    Query(q): Query<PreviewQuery>,
    request_headers: HeaderMap,
) -> Result<Response, AppError> {
    let max_edge = clamp_max(state.config.preview_max_edge, q.max)?;
    let edits = state.edits.get_edits_or_default(ctx.owner, id).await?;
    let render_revision = state
        .render
        .asset_revision(RenderIdentity::from(&ctx), id.source(), &edits)
        .await?;
    let etag = headers::etag(&format!(
        "{}-{}-{}-{}-{}-{}",
        edits.stable_hash(),
        max_edge,
        ctx.server_epoch,
        render_revision,
        q.clip as u8,
        q.hdr as u8
    ))?;
    let unchanged = etag_matches(&request_headers, &etag);
    if unchanged {
        let mut resp = StatusCode::NOT_MODIFIED.into_response();
        attach_validators(&mut resp, etag, headers::CACHE_REVALIDATE);
        return Ok(resp);
    }
    let mut resp = render_to_response(
        &state,
        &ctx,
        PreviewRequest {
            asset_id: id,
            edits,
            max_edge,
            preview_mode: PreviewMode::None,
            output_color_space: OutputColorSpace::SRgb,
            proof_color_space: None,
            gamut_warn: false,
            clip_warn: q.clip,
            lane: RenderLane::Base,
            roi: None,
            scopes: false,
            hdr: q.hdr,
            hdr_range: false,
            jpeg_quality: PERSISTED_JPEG_QUALITY,
        },
    )
    .await?;
    attach_validators(&mut resp, etag, headers::CACHE_REVALIDATE);
    Ok(resp)
}

pub async fn post_preview(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
    Json(body): Json<LivePreviewBody>,
) -> Result<Response, AppError> {
    let max_edge = clamp_max(state.config.preview_max_edge, body.max_edge)?;
    let edits = body.edits.clamped();
    let roi = parse_roi(body.roi)?;
    render_to_response(
        &state,
        &ctx,
        PreviewRequest {
            asset_id: id,
            edits,
            max_edge,
            preview_mode: body.preview_mode,
            output_color_space: body.output_color_space,
            proof_color_space: body.proof_color_space,
            gamut_warn: body.gamut_warn,
            clip_warn: body.clip_warn,
            lane: body.lane,
            roi,
            scopes: body.scopes,
            hdr: body.hdr,
            hdr_range: body.hdr_range,
            jpeg_quality: LIVE_JPEG_QUALITY,
        },
    )
    .await
}

pub async fn get_meta(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path((asset_id, meta_id)): Path<(AssetKey, Uuid)>,
) -> Result<Json<PreviewMeta>, AppError> {
    state
        .preview_meta
        .get_owned(meta_id, ctx.owner, asset_id)
        .await
        .map(Json)
        .ok_or(AppError::NotFound)
}

pub async fn get_scope(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path((asset_id, meta_id, kind)): Path<(AssetKey, Uuid, ScopeKind)>,
) -> Result<Response, AppError> {
    let encoded = state
        .preview_scopes
        .encode_owned(&state.preview_meta, ctx.owner, asset_id, meta_id, kind)
        .await
        .ok_or(AppError::NotFound)?;
    let mut resp = Response::new(Body::from(encoded));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(headers::CACHE_MINUTE),
    );
    Ok(resp)
}

struct PreviewRequest {
    asset_id: AssetKey,
    edits: Edits,
    max_edge: u32,
    preview_mode: PreviewMode,
    output_color_space: OutputColorSpace,
    proof_color_space: Option<OutputColorSpace>,
    gamut_warn: bool,
    clip_warn: bool,
    lane: RenderLane,
    roi: Option<CropRect>,
    scopes: bool,
    hdr: bool,
    hdr_range: bool,
    jpeg_quality: u8,
}

async fn render_to_response(
    state: &AppState,
    ctx: &AuthCtx,
    req: PreviewRequest,
) -> Result<Response, AppError> {
    let PreviewRequest {
        asset_id,
        edits,
        max_edge,
        preview_mode,
        output_color_space,
        proof_color_space,
        gamut_warn,
        clip_warn,
        lane,
        roi,
        scopes,
        hdr,
        hdr_range,
        jpeg_quality,
    } = req;
    let hdr_edits = edits.hdr;
    let render = state.render.clone();
    let identity = RenderIdentity::from(ctx);
    let key = RenderKey {
        owner: ctx.owner,
        server_epoch: ctx.server_epoch,
        asset_id,
        lane,
    };
    let tracker = state.queue.tracker(key).await;
    let token = tracker.next();
    let max_edge = if matches!(preview_mode, PreviewMode::MaskWeight { .. }) {
        max_edge.min(MASK_PREVIEW_MAX_EDGE)
    } else {
        max_edge
    };
    let warned = gamut_warn || clip_warn;
    let stores_meta = matches!(preview_mode, PreviewMode::None)
        && !warned
        && roi.is_none()
        && lane != RenderLane::Viewer;
    let opts = raw_pipeline::frame::RenderOptions {
        max_edge,
        quality: false,
        output: raw_pipeline::frame::OutputFormat::Jpeg {
            quality: jpeg_quality,
            subsampling: raw_pipeline::frame::JpegSubsampling::Chroma444,
        },
        output_color_space,
        proof_color_space,
        preview_mode: preview_mode.clone(),
        gamut_warn,
        clip_warn,
        roi,
        histogram: stores_meta,
        scopes: scopes && stores_meta,
        hdr: (hdr || hdr_range) && !warned,
        hdr_range: hdr_range && !warned,
        ..Default::default()
    };
    let work = render.render_timed(
        identity,
        ctx.immich.clone(),
        asset_id.source(),
        edits,
        opts,
        Some(token.clone()),
    );
    let guard = cancel_on_drop(token);
    let result = state.queue.enqueue::<_, _, RenderError>(key, work).await;
    DropGuard::dismiss(guard);
    let TimedRender {
        image: rendered,
        wall,
    } = match result {
        Some(Ok(r)) => r,
        Some(Err(e)) => return Err(e.into()),
        None => {
            return Err(AppError::Superseded);
        }
    };

    let scope_grids = rendered.scopes;
    let mut resp = Response::new(Body::from(rendered.bytes));
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg"));
    resp.headers_mut().insert(
        HeaderName::from_static(SERVER_TIMING_HEADER),
        headers::header_value(&server_timing(wall, &rendered.timings))?,
    );
    frame_hdr::attach(
        resp.headers_mut(),
        &hdr_edits,
        rendered.source_hdr,
        rendered.hdr_gain.is_some(),
    )?;
    if let Some(histogram) = rendered.histogram {
        let meta_id = Uuid::new_v4();
        let has_scopes = scope_grids.is_some();
        if let Some(grids) = scope_grids {
            state.preview_scopes.put(meta_id, grids).await;
        }
        let meta = PreviewMeta {
            owner: ctx.owner,
            asset_id,
            width: rendered.width,
            height: rendered.height,
            source_w: rendered.source_w,
            source_h: rendered.source_h,
            renderer: rendered.renderer.clone(),
            is_raw: rendered.is_raw,
            source_hdr: rendered.source_hdr,
            histogram,
            linear_histogram: rendered.linear_histogram.clone(),
            hdr_histogram: rendered.hdr_histogram.clone(),
            has_scopes,
        };
        state.preview_meta.put(meta_id, meta).await;
        resp.headers_mut().insert(
            HeaderName::from_static(META_HEADER),
            headers::header_value(&meta_id.to_string())?,
        );
    }
    Ok(resp.into_response())
}

fn server_timing(wall: Duration, stages: &[StageTiming]) -> String {
    let encode = stages
        .iter()
        .filter(|s| s.stage == raw_pipeline::timing::ENCODE)
        .map(|s| s.wall)
        .sum::<Duration>()
        .min(wall);
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    format!(
        "render;dur={:.1}, encode;dur={:.1}",
        ms(wall - encode),
        ms(encode)
    )
}

pub(super) fn clamp_max(default: u32, requested: Option<u32>) -> Result<u32, AppError> {
    let value = requested.unwrap_or(default);
    if !(64..=65535).contains(&value) {
        return Err(AppError::BadRequest(format!(
            "max_edge out of range: {value}"
        )));
    }
    Ok(value.min(default))
}

pub(crate) fn parse_roi(roi: Option<[f32; 4]>) -> Result<Option<CropRect>, AppError> {
    let Some([x, y, w, h]) = roi else {
        return Ok(None);
    };
    let valid = [x, y, w, h].iter().all(|v| v.is_finite())
        && w > 0.0
        && h > 0.0
        && x >= 0.0
        && y >= 0.0
        && x + w <= 1.0
        && y + h <= 1.0;
    if !valid {
        return Err(AppError::BadRequest(format!(
            "roi out of range: [{x}, {y}, {w}, {h}]"
        )));
    }
    Ok(Some(CropRect { x, y, w, h }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_timing_splits_encode_from_render() {
        let stages = [
            StageTiming {
                stage: raw_pipeline::timing::DISPLAY,
                wall: Duration::from_millis(9),
                gpu: None,
            },
            StageTiming {
                stage: raw_pipeline::timing::ENCODE,
                wall: Duration::from_millis(4),
                gpu: None,
            },
        ];
        let value = server_timing(Duration::from_millis(20), &stages);
        if value != "render;dur=16.0, encode;dur=4.0" {
            panic!("server timing: {value}");
        }
        let value = server_timing(Duration::from_millis(2), &stages);
        if value != "render;dur=0.0, encode;dur=2.0" {
            panic!("clamped server timing: {value}");
        }
    }

    #[test]
    fn parse_roi_accepts_inside_unit_square() {
        let rect = parse_roi(Some([0.25, 0.5, 0.5, 0.5])).unwrap().unwrap();
        if rect.x != 0.25 || rect.y != 0.5 || rect.w != 0.5 || rect.h != 0.5 {
            panic!("unexpected rect: {rect:?}");
        }
        if parse_roi(None).unwrap().is_some() {
            panic!("absent roi should stay absent");
        }
    }

    #[test]
    fn parse_roi_rejects_bad_rects() {
        let cases = [
            [-0.1, 0.0, 0.5, 0.5],
            [0.0, 0.0, 0.0, 0.5],
            [0.0, 0.0, 0.5, -0.5],
            [0.6, 0.0, 0.5, 0.5],
            [0.0, 0.6, 0.5, 0.5],
            [f32::NAN, 0.0, 0.5, 0.5],
            [0.0, 0.0, f32::INFINITY, 0.5],
        ];
        for case in cases {
            if parse_roi(Some(case)).is_ok() {
                panic!("accepted invalid roi: {case:?}");
            }
        }
    }
}
