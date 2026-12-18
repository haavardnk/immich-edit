use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use raw_pipeline::gpu::memory::GpuMemory;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::{RedactedConfig, RendererMode};
use crate::error::AppError;
use crate::host::{HostInfo, host_info};
use crate::immich::ImmichConnectionStatus;
use crate::routes::auth::AuthCtx;
use crate::services::render::RendererKind;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct Health {
    pub status: &'static str,
    pub version: &'static str,
    pub renderer_mode: RendererMode,
    pub renderer_active: RendererKind,
    pub gpu_adapter: Option<String>,
    pub gpu_software: bool,
    pub gpu_memory: Option<GpuMemory>,
    pub host: &'static HostInfo,
    pub heif_codecs: raw_pipeline::encode::codecs::HeifCodecs,
    pub immich_reachable: bool,
    pub immich_status: ImmichConnectionStatus,
    pub immich_version: Option<String>,
    pub db_ready: bool,
    pub db_migration_version: Option<i64>,
    pub config: RedactedConfig,
}

pub async fn live() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

pub async fn immich_ping(ctx: AuthCtx) -> Result<StatusCode, AppError> {
    ctx.immich.ping().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize)]
pub struct ImmichCapabilitiesBody {
    pub immich_version: Option<String>,
    pub external_host: Option<String>,
    pub structured_search: bool,
    pub structured_smart: bool,
    pub album_pin: bool,
    pub tag_rename: bool,
    pub smart_search: bool,
    pub ocr: bool,
    pub trash: bool,
    pub trash_days: Option<u32>,
}

pub async fn immich_capabilities(
    State(state): State<AppState>,
    ctx: AuthCtx,
) -> Json<ImmichCapabilitiesBody> {
    let caps = state.capabilities.get(ctx.server_epoch, &ctx.immich).await;
    Json(ImmichCapabilitiesBody {
        immich_version: caps.version.map(|version| version.to_string()),
        structured_search: caps.structured_search,
        structured_smart: caps.structured_smart,
        album_pin: caps.album_pin,
        tag_rename: caps.tag_rename,
        smart_search: caps.smart_search,
        ocr: caps.ocr,
        trash: caps.trash,
        trash_days: caps.trash_days,
        external_host: caps.external_host,
    })
}

pub async fn health(State(state): State<AppState>, ctx: AuthCtx) -> Json<Health> {
    let immich_status = ImmichConnectionStatus::from_ping(ctx.immich.ping().await);
    let immich_version = if immich_status.ok {
        ctx.immich
            .server_version()
            .await
            .ok()
            .map(|version| version.to_string())
    } else {
        None
    };
    let db_ready = state.edits.ready().await.is_ok();
    let db_migration_version = state.edits.migration_version().await.ok().flatten();
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        renderer_mode: state.config.renderer,
        renderer_active: state.render.active(),
        gpu_adapter: state.render.gpu_label().map(|s| s.to_string()),
        gpu_software: state.render.software_gpu(),
        gpu_memory: state.render.gpu_memory(),
        host: host_info(),
        heif_codecs: raw_pipeline::encode::codecs::heif_codecs(),
        immich_reachable: immich_status.ok,
        immich_status,
        immich_version,
        db_ready,
        db_migration_version,
        config: state.config.redacted(),
    })
}
