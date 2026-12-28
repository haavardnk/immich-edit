use std::path::Path;
use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::StatusCode;
use axum::http::header::{HeaderName, HeaderValue};
use axum::middleware::{from_fn, from_fn_with_state, map_response};
use axum::routing::{get, patch, post, put};
use tower::ServiceBuilder;
use tower_governor::GovernorLayer;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::GlobalKeyExtractor;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::compression::predicate::{DefaultPredicate, NotForContentType, Predicate};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{
    MakeRequestId, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use uuid::Uuid;

use crate::error::api_not_found;
use crate::routes;
use crate::state::AppState;
use crate::telemetry::http::{REQUEST_ID_HEADER, report_rejection, trace_layer};

mod cors;
mod middleware;
mod static_files;
mod timeouts;

use cors::build_cors;
use middleware::{
    auth_middleware, count_timeouts, csrf_guard, inject_auth_context, request_id_scope,
    resolve_client_meta,
};

#[derive(Clone, Default)]
struct UuidRequestId;

impl MakeRequestId for UuidRequestId {
    fn make_request_id<B>(&mut self, _req: &http::Request<B>) -> Option<RequestId> {
        let id = Uuid::new_v4().to_string();
        HeaderValue::from_str(&id).ok().map(RequestId::new)
    }
}

#[cfg(feature = "ml")]
fn model_routes() -> Router<AppState> {
    Router::new()
        .route("/masks/models", get(routes::models::list))
        .route("/assets/{id}/masks/generate", post(routes::masks::generate))
        .route("/masks/rebake", post(routes::masks::rebake))
        .route("/assets/{id}/masks/click", post(routes::masks::click))
        .route("/assets/{id}/depth", post(routes::depth::generate))
        .route(
            "/assets/{id}/denoise",
            get(routes::denoise::status).post(routes::denoise::start),
        )
        .route("/admin/masks/default", put(routes::models::select))
        .route(
            "/admin/models/{id}",
            post(routes::models::install).delete(routes::models::remove),
        )
        .route(
            "/admin/models/{id}/install",
            axum::routing::delete(routes::models::cancel_install),
        )
}

#[cfg(not(feature = "ml"))]
fn model_routes() -> Router<AppState> {
    Router::new()
}

pub fn router(state: AppState) -> Router {
    let web_dir = std::env::var("WEB_DIR").unwrap_or_else(|_| "./web".into());
    router_with_web_dir(state, Path::new(&web_dir))
}

pub fn router_with_web_dir(state: AppState, web_dir: &Path) -> Router {
    let heavy_cfg = std::sync::Arc::new(
        GovernorConfigBuilder::default()
            .key_extractor(GlobalKeyExtractor)
            .per_millisecond(2000)
            .burst_size(20)
            .finish()
            .expect("heavy governor config"),
    );
    let heavy = GovernorLayer::new(heavy_cfg);

    let request_timeout = Duration::from_secs(state.config.request_timeout_secs);
    let export_timeout = timeouts::export_request_timeout(&state.config);

    let exports = Router::new()
        .route(
            "/assets/{id}/export",
            get(routes::export::get_export).post(routes::export::post_export),
        )
        .route(
            "/assets/{id}/export/immich",
            post(routes::export::post_export_immich),
        )
        .layer(heavy)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            export_timeout,
        ))
        .layer(from_fn_with_state(state.clone(), count_timeouts));

    let api = Router::new()
        .route("/health", get(routes::health::health))
        .route("/health/live", get(routes::health::live))
        .route("/immich/ping", get(routes::health::immich_ping))
        .route(
            "/immich/capabilities",
            get(routes::health::immich_capabilities),
        )
        .route("/auth/login/password", post(routes::auth::login_password))
        .route("/auth/login/api-key", post(routes::auth::login_api_key))
        .route("/auth/providers", get(routes::auth::oauth::providers))
        .route("/auth/oauth/start", post(routes::auth::oauth::start))
        .route("/auth/oauth/callback", post(routes::auth::oauth::callback))
        .route("/auth/logout", post(routes::auth::logout_session))
        .route("/auth/me", get(routes::auth::me))
        .route("/auth/sessions", get(routes::auth::list_sessions))
        .route(
            "/auth/sessions/{id}",
            axum::routing::delete(routes::auth::revoke_session),
        )
        .route(
            "/auth/sessions/revoke-all",
            post(routes::auth::revoke_all_sessions),
        )
        .route("/admin/users", get(routes::admin::list_users))
        .route("/admin/users/{id}/access", put(routes::admin::set_access))
        .route(
            "/admin/users/{id}/data",
            axum::routing::delete(routes::admin::purge_user_data),
        )
        .route("/admin/instance", get(routes::admin::instance_info))
        .route("/admin/instance/rebind", post(routes::admin::rebind))
        .route(
            "/admin/render-defaults",
            get(routes::admin::render_defaults).put(routes::admin::set_render_defaults),
        )
        .route(
            "/admin/map-settings",
            get(routes::map::settings).put(routes::map::update_settings),
        )
        .route("/setup/status", get(routes::setup::status))
        .route("/setup/complete", post(routes::setup::complete))
        .route("/setup/providers", get(routes::setup::oauth::providers))
        .route("/setup/oauth/start", post(routes::setup::oauth::start))
        .route(
            "/setup/oauth/complete",
            post(routes::setup::oauth::complete),
        )
        .route("/debug/timings", get(routes::debug::timings))
        .route(
            "/client-log",
            post(routes::client_log::post)
                .layer(DefaultBodyLimit::max(routes::client_log::BODY_LIMIT)),
        )
        .route(
            "/albums",
            get(routes::albums::list).post(routes::albums::create),
        )
        .route("/albums/membership", post(routes::membership::albums))
        .route(
            "/albums/{id}",
            get(routes::albums::detail)
                .patch(routes::albums::update)
                .delete(routes::albums::delete),
        )
        .route(
            "/albums/{id}/membership",
            axum::routing::delete(routes::albums::leave),
        )
        .route(
            "/albums/{id}/assets",
            put(routes::albums::add_assets).delete(routes::albums::remove_assets),
        )
        .route("/people", get(routes::people::list))
        .route("/people/{id}/thumb", get(routes::people::thumbnail))
        .route("/users/{id}", get(routes::users::detail))
        .route(
            "/tags",
            get(routes::tags::list)
                .put(routes::tags::upsert)
                .post(routes::tags::create),
        )
        .route("/tags/membership", post(routes::membership::tags))
        .route(
            "/tags/{tag_id}",
            patch(routes::tags::update).delete(routes::tags::delete),
        )
        .route(
            "/tags/{tag_id}/assets",
            put(routes::tags::tag_assets).delete(routes::tags::untag_assets),
        )
        .route("/folders/paths", get(routes::folders::paths))
        .route("/folders/assets", get(routes::folders::assets))
        .route("/search/metadata", post(routes::search::metadata))
        .route("/search/smart", post(routes::search::smart))
        .route("/search/statistics", post(routes::search::statistics))
        .route("/search/months", post(routes::search::months))
        .route("/search/window", post(routes::search::window))
        .route("/search/locate", post(routes::search::locate))
        .route("/search/counts", post(routes::search::counts))
        .route("/search/suggestions", post(routes::search::suggestions))
        .route("/edits", get(routes::edits::list))
        .route("/hdr-files", get(routes::hdr_files::list))
        .route(
            "/presets",
            get(routes::presets::list).post(routes::presets::create),
        )
        .route(
            "/presets/{id}",
            get(routes::presets::get)
                .put(routes::presets::update)
                .delete(routes::presets::delete),
        )
        .route("/presets/{id}/favorite", put(routes::presets::favorite))
        .route(
            "/export-presets",
            get(routes::export_presets::list).post(routes::export_presets::create),
        )
        .route(
            "/export-presets/default",
            put(routes::export_presets::set_default),
        )
        .route(
            "/export-presets/{id}",
            put(routes::export_presets::update).delete(routes::export_presets::delete),
        )
        .route("/export-outputs/query", post(routes::export_outputs::query))
        .route(
            "/places",
            get(routes::places::list).post(routes::places::create),
        )
        .route(
            "/places/recent",
            post(routes::places::remember).delete(routes::places::clear_recent),
        )
        .route(
            "/places/{id}",
            put(routes::places::update).delete(routes::places::delete),
        )
        .route("/places/{id}/used", post(routes::places::used))
        .route(
            "/saved-views",
            get(routes::saved_views::list).post(routes::saved_views::create),
        )
        .route(
            "/saved-views/{id}",
            put(routes::saved_views::update).delete(routes::saved_views::delete),
        )
        .route(
            "/appearance",
            get(routes::appearance::get).put(routes::appearance::update),
        )
        .route(
            "/preferences",
            get(routes::preferences::get).patch(routes::preferences::update),
        )
        .route(
            "/jobs",
            get(routes::jobs::list)
                .post(routes::jobs::create)
                .delete(routes::jobs::clear),
        )
        .route(
            "/imports",
            get(routes::imports::list).post(routes::imports::create),
        )
        .route(
            "/imports/{id}",
            get(routes::imports::get).delete(routes::imports::discard),
        )
        .route("/imports/server", get(routes::imports::server))
        .route("/imports/known", post(routes::imports::known))
        .route("/imports/layout", post(routes::imports::layout))
        .route("/imports/{id}/resume", post(routes::imports::resume))
        .route("/imports/{id}/finish", post(routes::imports::finish))
        .route(
            "/imports/{id}/files/{position}",
            put(routes::imports::append)
                .layer(DefaultBodyLimit::max(routes::imports::MAX_CHUNK_BYTES)),
        )
        .route("/libraries/check", post(routes::libraries::check))
        .route("/libraries/{id}/confirm", post(routes::libraries::confirm))
        .route("/jobs/{id}", get(routes::jobs::get))
        .route("/jobs/{id}/cancel", post(routes::jobs::cancel))
        .route("/jobs/{id}/retry", post(routes::jobs::retry))
        .route("/jobs/{id}/download", get(routes::jobs::download))
        .route("/jobs/{id}/events", get(routes::jobs::events))
        .route(
            "/assets/{id}",
            get(routes::assets::detail).put(routes::assets::update),
        )
        .route(
            "/assets/location",
            axum::routing::delete(routes::assets::remove_location),
        )
        .route("/assets/locations", put(routes::assets::locations))
        .route("/assets/capture-time", put(routes::assets::capture_time))
        .route("/assets/summaries", post(routes::assets::summaries))
        .route("/map/config", get(routes::map::config))
        .route("/map/markers", get(routes::map::markers))
        .route("/map/reverse-geocode", get(routes::map::reverse_geocode))
        .route("/map/search", get(routes::map::search))
        .route("/trash", post(routes::trash::trash))
        .route("/trash/restore", post(routes::trash::restore))
        .route("/assets/{id}/thumb", get(routes::assets::thumbnail))
        .route("/assets/{id}/video", get(routes::assets::playback))
        .route(
            "/assets/{id}/copies",
            get(routes::copies::list).post(routes::copies::create),
        )
        .route(
            "/copies/{id}",
            patch(routes::copies::rename).delete(routes::copies::delete),
        )
        .route("/assets/{id}/edited-thumb", get(routes::edited_thumb::get))
        .route(
            "/assets/{id}/hdr-thumb",
            get(routes::edited_thumb::get_hdr_file),
        )
        .route(
            "/assets/{id}/presets/{preset_id}/thumb",
            get(routes::presets::thumb),
        )
        .route("/assets/{id}/faces", get(routes::faces::list))
        .route(
            "/assets/{id}/edits",
            get(routes::edits::get)
                .put(routes::edits::put)
                .delete(routes::edits::delete),
        )
        .route("/assets/{id}/edits/auto", post(routes::edits::auto))
        .route("/assets/{id}/edits/history", get(routes::edits::history))
        .route("/assets/{id}/edits/restore", post(routes::edits::restore))
        .route(
            "/assets/{id}/snapshots",
            get(routes::snapshots::list).post(routes::snapshots::create),
        )
        .route(
            "/assets/{id}/snapshots/{snapshot_id}",
            patch(routes::snapshots::update).delete(routes::snapshots::delete),
        )
        .route(
            "/assets/{id}/snapshots/{snapshot_id}/restore",
            post(routes::snapshots::restore),
        )
        .route(
            "/assets/{id}/edits/white-balance",
            post(routes::edits::white_balance_sample),
        )
        .route(
            "/assets/{id}/edits/white-balance/auto",
            post(routes::edits::white_balance_auto),
        )
        .route(
            "/assets/{id}/edits/white-balance/as-shot",
            post(routes::edits::white_balance_as_shot),
        )
        .route(
            "/assets/{id}/lens-profile",
            get(routes::lens_profile::get_lens_profile),
        )
        .route(
            "/assets/{id}/lens-profiles",
            get(routes::lens_profile::get_lens_profiles),
        )
        .route(
            "/assets/{id}/preview",
            get(routes::preview::get_preview).post(routes::preview::post_preview),
        )
        .route(
            "/assets/{id}/preview/hdr",
            get(routes::preview::get_frame_hdr),
        )
        .route(
            "/assets/{id}/preview/meta/{meta_id}",
            get(routes::preview::get_meta),
        )
        .route(
            "/assets/{id}/preview/meta/{meta_id}/scope/{kind}",
            get(routes::preview::get_scope),
        )
        .route("/assets/{id}/source", post(routes::source::post_source))
        .route("/frames/warm", post(routes::frames::warm))
        .route("/rasters", post(routes::rasters::upload))
        .route("/rasters/{raster_id}", get(routes::rasters::get))
        .route("/rasters/{raster_id}/meta", get(routes::rasters::meta))
        .merge(model_routes())
        .merge(
            Router::new()
                .route("/luts", get(routes::luts::list).post(routes::luts::import))
                .route("/luts/{id}", axum::routing::delete(routes::luts::delete))
                .route("/luts/{id}/cube", get(routes::luts::cube))
                .route("/dcp", get(routes::dcp::list).post(routes::dcp::import))
                .route("/dcp/match", get(routes::dcp::match_camera))
                .route("/dcp/fitting", get(routes::dcp::fitting))
                .route("/dcp/{id}", axum::routing::delete(routes::dcp::delete))
                .route("/dcp/{id}/raw", get(routes::dcp::raw))
                .route(
                    "/watermarks",
                    get(routes::watermarks::list).post(routes::watermarks::import),
                )
                .route(
                    "/watermarks/{id}",
                    axum::routing::delete(routes::watermarks::delete),
                )
                .route("/watermarks/{id}/png", get(routes::watermarks::png))
                .layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        )
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            request_timeout,
        ))
        .layer(from_fn_with_state(state.clone(), count_timeouts))
        .merge(exports)
        .fallback(api_not_found)
        .layer(from_fn(auth_middleware))
        .layer(from_fn_with_state(state.clone(), inject_auth_context))
        .layer(from_fn_with_state(state.clone(), csrf_guard))
        .layer(from_fn_with_state(state.clone(), resolve_client_meta))
        .layer(from_fn(request_id_scope))
        .layer(map_response(report_rejection));

    let mut root = Router::new().nest("/api", api);
    if let Some(web) = static_files::router(web_dir) {
        root = root.fallback_service(web);
    }

    let body_bytes = (state.config.max_body_mb as usize).saturating_mul(1024 * 1024);
    let cors = build_cors(&state.config.allowed_origins);

    root.with_state(state).layer(
        ServiceBuilder::new()
            .layer(SetRequestIdLayer::new(
                REQUEST_ID_HEADER.clone(),
                UuidRequestId,
            ))
            .layer(PropagateRequestIdLayer::new(REQUEST_ID_HEADER.clone()))
            .layer(trace_layer())
            .layer(CatchPanicLayer::new())
            .layer(SetResponseHeaderLayer::if_not_present(
                HeaderName::from_static("x-content-type-options"),
                HeaderValue::from_static("nosniff"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                HeaderName::from_static("referrer-policy"),
                HeaderValue::from_static("no-referrer"),
            ))
            .layer(SetResponseHeaderLayer::if_not_present(
                HeaderName::from_static("x-frame-options"),
                HeaderValue::from_static("DENY"),
            ))
            .layer(
                CompressionLayer::new().compress_when(
                    DefaultPredicate::new()
                        .and(NotForContentType::const_new(
                            routes::source::SOURCE_CONTENT_TYPE,
                        ))
                        .and(NotForContentType::const_new("video/"))
                        .and(NotForContentType::const_new("audio/")),
                ),
            )
            .layer(DefaultBodyLimit::max(body_bytes))
            .layer(RequestBodyLimitLayer::new(body_bytes))
            .layer(TimeoutLayer::with_status_code(
                StatusCode::REQUEST_TIMEOUT,
                request_timeout.max(export_timeout),
            ))
            .layer(cors),
    )
}
