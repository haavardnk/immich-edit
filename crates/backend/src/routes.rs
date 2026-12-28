pub mod admin;
pub mod albums;
pub mod appearance;
pub mod asset_ids;
pub mod assets;
pub mod auth;
pub mod client_log;
pub mod copies;
pub mod dcp;
pub mod debug;
#[cfg(feature = "ml")]
pub mod denoise;
#[cfg(feature = "ml")]
pub mod depth;
pub mod edited_thumb;
pub mod edits;
pub mod export;
pub mod export_outputs;
pub mod export_presets;
pub mod faces;
pub mod folders;
pub mod frames;
pub mod hdr_files;
pub mod headers;
pub mod health;
pub mod imports;
pub mod jobs;
pub mod lens_profile;
pub mod libraries;
pub mod luts;
pub mod map;
#[cfg(feature = "ml")]
pub mod masks;
pub mod membership;
#[cfg(feature = "ml")]
pub mod models;
pub mod people;
pub mod places;
pub mod preferences;
pub mod presets;
pub mod preview;
pub mod rasters;
pub mod saved_views;
pub mod search;
pub mod setup;
pub mod snapshots;
pub mod source;
pub mod tags;
pub mod trash;
pub mod users;
pub mod watermarks;

use axum::body::Body;
use axum::http::{HeaderValue, header};
use axum::response::Response;

pub(crate) fn immutable_bytes(bytes: Vec<u8>, content_type: &'static str) -> Response {
    let mut resp = Response::new(Body::from(bytes));
    let headers = resp.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(headers::CACHE_IMMUTABLE),
    );
    resp
}
