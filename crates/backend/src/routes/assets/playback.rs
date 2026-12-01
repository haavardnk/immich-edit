use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, header};
use axum::response::Response;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::immich::ClientTimeout;
use crate::routes::auth::AuthCtx;
use crate::routes::auth::extract::session_client;
use crate::routes::headers::CACHE_NO_CACHE;
use crate::state::AppState;

const PASSED: [HeaderName; 5] = [
    header::CONTENT_LENGTH,
    header::CONTENT_RANGE,
    header::ACCEPT_RANGES,
    header::ETAG,
    header::LAST_MODIFIED,
];

const OPAQUE: HeaderValue = HeaderValue::from_static("application/octet-stream");

pub async fn playback(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
    request_headers: HeaderMap,
) -> Result<Response, AppError> {
    if id.is_copy() {
        return Err(AppError::BadRequest("Virtual copies have no video".into()));
    }
    let immich = session_client(
        &state,
        ctx.session_id,
        ctx.auth_kind,
        &ctx.cred,
        ClientTimeout::Unbounded,
    )
    .await?;
    let idle = Duration::from_secs(state.config.original_timeout_secs);
    let video = immich
        .video_playback(id.source(), &request_headers, idle)
        .await?;
    let mut resp = Response::builder()
        .status(video.status())
        .header(header::CONTENT_TYPE, media_type(video.headers()));
    for name in PASSED {
        if let Some(value) = video.headers().get(&name) {
            resp = resp.header(name, value.clone());
        }
    }
    resp.header(
        header::CACHE_CONTROL,
        HeaderValue::from_static(CACHE_NO_CACHE),
    )
    .body(Body::from_stream(video.into_stream()))
    .map_err(|e| AppError::internal("build playback response", &e))
}

fn media_type(headers: &HeaderMap) -> HeaderValue {
    headers
        .get(header::CONTENT_TYPE)
        .filter(|value| {
            value.to_str().is_ok_and(|mime| {
                let mime = mime.to_ascii_lowercase();
                mime.starts_with("video/") || mime.starts_with("audio/")
            })
        })
        .cloned()
        .unwrap_or(OPAQUE)
}
