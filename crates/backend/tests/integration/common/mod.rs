use immich_edit_backend::app;
use immich_edit_backend::config::{Config, MlRuntimeMode, RendererMode};
use immich_edit_backend::immich::client::ImmichUser;
use immich_edit_backend::services::asset_counts::AssetCountCache;
use immich_edit_backend::services::auth_store::{AuthKind, AuthStore};
use immich_edit_backend::services::crypto::InstanceCrypto;
use immich_edit_backend::services::dcp_store::DcpStore;
#[cfg(feature = "ml")]
use immich_edit_backend::services::denoise::DenoiseService;
use immich_edit_backend::services::denoise_store::DenoiseStore;
use immich_edit_backend::services::edited_thumb::EditedThumbService;
use immich_edit_backend::services::edits_store::EditsStore;
#[cfg(feature = "ml")]
use immich_edit_backend::services::embedding_cache::EmbeddingCache;
use immich_edit_backend::services::imports::{ImportStaging, ImportStore};
use immich_edit_backend::services::instance_store::{InstanceStore, InstanceStoreError};
use immich_edit_backend::services::job_store::JobStore;
use immich_edit_backend::services::libraries::{Libraries, LibraryStore};
use immich_edit_backend::services::login_limiter::LoginLimiter;
use immich_edit_backend::services::lut_store::LutStore;
#[cfg(feature = "ml")]
use immich_edit_backend::services::ml_runtime::InferencePermits;
#[cfg(feature = "ml")]
use immich_edit_backend::services::model_install::ModelInstaller;
#[cfg(feature = "ml")]
use immich_edit_backend::services::model_store::ModelStore;
use immich_edit_backend::services::preview_meta::PreviewMetaStore;
use immich_edit_backend::services::preview_scopes::PreviewScopeStore;
use immich_edit_backend::services::raster_store::RasterStore;
use immich_edit_backend::services::render::{DenoiseInputs, RenderCacheOptions, RenderService};
use immich_edit_backend::services::render_queue::RenderQueue;
use immich_edit_backend::services::search::SearchCaches;
use immich_edit_backend::services::search::filter::Scope;
#[cfg(feature = "ml")]
use immich_edit_backend::services::segment::SegmentService;
use immich_edit_backend::services::watermark_store::WatermarkStore;
use immich_edit_backend::state::AppState;
use std::sync::Arc;
use uuid::Uuid;
use wiremock::MockServer;

#[cfg(feature = "ml")]
mod denoise;
mod edits;
mod export_conflict;
mod export_jobs;
mod http;
mod immich;
mod imports;
mod jobs;
mod libraries;
mod logs;
#[cfg(feature = "ml")]
mod models;
pub mod search_library;

#[cfg(feature = "ml")]
pub use denoise::*;
pub use edits::*;
pub use export_conflict::*;
pub use export_jobs::*;
pub use http::*;
pub use immich::*;
pub use imports::*;
pub use jobs::*;
pub use libraries::*;
pub use logs::*;
#[cfg(feature = "ml")]
pub use models::*;

pub const TEST_API_KEY: &str = "test-key";
pub const MEMBER_API_KEY: &str = "member-key";

pub fn test_user_id() -> Uuid {
    Uuid::parse_str("99999999-8888-7777-6666-555555555555").unwrap()
}

pub fn member_user_id() -> Uuid {
    Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap()
}

pub async fn test_state(server: &MockServer) -> AppState {
    guard_search_shapes(server).await;
    let cache_dir = tempfile::tempdir().unwrap().keep();
    let config = Config {
        bind_addr: "127.0.0.1:0".into(),
        bind_socket: "127.0.0.1:0".parse().unwrap(),
        data_dir: cache_dir.clone(),
        cache_dir: cache_dir.clone(),
        preview_max_edge: 1024,
        render_max_concurrency: 1,
        thumb_max_concurrency: 1,
        mask_cache_mb: 1024,
        embedding_cache_mb: 512,
        denoise_cache_mb: 512,
        import_staging_gb: 50,
        library_path_map: Default::default(),
        raw_frame_cache_mb: 256,
        quality_frame_cache_mb: 256,
        gpu_texture_cache_mb: Some(256),
        gpu_memory_budget_mb: None,
        renderer: RendererMode::Cpu,
        gpu_timestamps: false,
        database_url: "sqlite::memory:".into(),
        allowed_origins: Vec::new(),
        trusted_proxies: immich_edit_backend::config::default_trusted_proxies(),
        max_body_mb: 128,
        request_timeout_secs: 60,
        original_timeout_secs: 120,
        export_timeout_secs: 300,
        ml_runtime: MlRuntimeMode::Off,
        ml_max_edge: 2048,
        ml_max_concurrency: 1,
        ml_idle_secs: 60,
        cf_access: None,
    };
    let _ = server;
    let edits = EditsStore::migrated_memory().await.unwrap();
    let rasters = RasterStore::new(&cache_dir, 1024, edits.pool())
        .await
        .unwrap();
    let instance = InstanceStore::new(edits.pool());
    let crypto =
        Arc::new(InstanceCrypto::load_or_create(&cache_dir.join("instance.key"), false).unwrap());
    let auth = AuthStore::new(edits.pool(), crypto.clone());
    let login_limiter = Arc::new(LoginLimiter::new());
    let luts = LutStore::new(edits.pool(), &cache_dir).unwrap();
    let watermarks = WatermarkStore::new(edits.pool(), &cache_dir).unwrap();
    let dcp = DcpStore::new(edits.pool(), &cache_dir).unwrap();
    let jobs = JobStore::new(edits.pool(), crypto.clone());
    #[cfg(feature = "ml")]
    let models = ModelStore::new(edits.pool(), &cache_dir).unwrap();
    #[cfg(feature = "ml")]
    let installs = ModelInstaller::new(models.clone());
    #[cfg(feature = "ml")]
    let embeddings = EmbeddingCache::new(&cache_dir, 512).unwrap();
    #[cfg(feature = "ml")]
    let inference = InferencePermits::new(config.ml_max_concurrency);
    #[cfg(feature = "ml")]
    let segment = SegmentService::new(&config, models.clone(), embeddings, inference.clone());
    let denoise_store = DenoiseStore::new(&cache_dir, 512).unwrap();
    #[cfg(feature = "ml")]
    let denoise_inputs = DenoiseInputs::new(denoise_store, models.clone());
    #[cfg(not(feature = "ml"))]
    let denoise_inputs = DenoiseInputs::new(denoise_store);
    let render = RenderService::new(
        RenderCacheOptions {
            raw_frame_cache_mb: 256,
            quality_frame_cache_mb: 256,
            gpu_texture_cache_mb: Some(256),
            gpu_memory_budget_mb: None,
        },
        RendererMode::Cpu,
        false,
        rasters.clone(),
        luts.clone(),
        dcp.clone(),
        denoise_inputs,
    );
    #[cfg(feature = "ml")]
    let denoise = DenoiseService::new(&config, render.clone(), models.clone(), inference);
    let queue = RenderQueue::new(1, 1);
    AppState {
        config: Arc::new(config.clone()),
        crypto,
        instance,
        auth,
        login_limiter,
        client_log_limiter: Arc::new(immich_edit_backend::routes::client_log::report_window()),
        providers: immich_edit_backend::services::oauth_providers::ProviderCache::new(),
        capabilities: immich_edit_backend::services::immich_capabilities::CapabilityCache::new(),
        map: immich_edit_backend::services::map::MapService::new(
            immich_edit_backend::services::map::MapSettings::default(),
        ),
        libraries: Libraries::new(
            LibraryStore::new(edits.pool()),
            config.library_path_map.clone(),
            cache_dir.clone(),
        ),
        imports: ImportStaging::new(&cache_dir, 50 << 30, ImportStore::new(edits.pool())).unwrap(),
        edits,
        jobs,
        render,
        edited_thumb: EditedThumbService::new(&cache_dir, queue.clone()).unwrap(),
        hdr_scan: Default::default(),
        queue,
        preview_meta: PreviewMetaStore::new(),
        preview_scopes: PreviewScopeStore::new(),
        rasters,
        luts,
        watermarks,
        dcp,
        #[cfg(feature = "ml")]
        models,
        #[cfg(feature = "ml")]
        installs,
        #[cfg(feature = "ml")]
        segment,
        #[cfg(feature = "ml")]
        denoise,
        tag_counts: AssetCountCache::new(Scope::Tag),
        people_counts: AssetCountCache::new(Scope::Person),
        search_caches: SearchCaches::default(),
        stack_locks: Default::default(),
        export_output_locks: Default::default(),
    }
}

pub fn router(state: AppState) -> axum::Router {
    app::router(state)
}

pub fn admin_user() -> ImmichUser {
    ImmichUser {
        id: test_user_id(),
        email: "admin@test.local".into(),
        name: "Admin".into(),
        is_admin: true,
    }
}

pub async fn seed_session(server: &MockServer, state: &AppState) -> String {
    seed_session_as(server, state, admin_user(), AuthKind::ApiKey).await
}

pub async fn seed_session_as(
    server: &MockServer,
    state: &AppState,
    user: ImmichUser,
    kind: AuthKind,
) -> String {
    seed_session_with_cred(server, state, user, kind, TEST_API_KEY.as_bytes()).await
}

pub async fn seed_session_with_cred(
    server: &MockServer,
    state: &AppState,
    user: ImmichUser,
    kind: AuthKind,
    cred: &[u8],
) -> String {
    if !matches!(
        state.instance.claim(&server.uri()).await,
        Ok(_) | Err(InstanceStoreError::AlreadyConfigured)
    ) {
        panic!("claim failed");
    }
    let cfg = state.instance.get().await.unwrap();
    let rec = state.auth.upsert_user(&user).await.unwrap();
    state
        .auth
        .create_session(rec.id, kind, cred, cfg.server_epoch, None, None)
        .await
        .unwrap()
}

pub async fn seed_and_wrap(server: &MockServer, state: AppState) -> axum::Router {
    let token = seed_session(server, &state).await;
    wrap_auth(app::router(state), token)
}

pub async fn test_app(server: &MockServer) -> axum::Router {
    seed_and_wrap(server, test_state(server).await).await
}

pub async fn seed_member_session(server: &MockServer, state: &AppState) -> String {
    let user = ImmichUser {
        id: member_user_id(),
        email: "member@test.local".into(),
        name: "Member".into(),
        is_admin: false,
    };
    seed_session_as(server, state, user, AuthKind::ApiKey).await
}

pub async fn two_owner_apps(server: &MockServer) -> (axum::Router, axum::Router) {
    let (_, admin, member) = two_owner_state(server).await;
    (admin, member)
}

pub async fn two_owner_state(server: &MockServer) -> (AppState, axum::Router, axum::Router) {
    let state = test_state(server).await;
    let (admin, member) = two_owner_routers(server, state.clone()).await;
    (state, admin, member)
}

pub async fn two_owner_routers(
    server: &MockServer,
    state: AppState,
) -> (axum::Router, axum::Router) {
    let member = ImmichUser {
        id: member_user_id(),
        email: "member@test.local".into(),
        name: "Member".into(),
        is_admin: false,
    };
    let admin_token = seed_session_with_cred(
        server,
        &state,
        admin_user(),
        AuthKind::ApiKey,
        TEST_API_KEY.as_bytes(),
    )
    .await;
    let member_token = seed_session_with_cred(
        server,
        &state,
        member,
        AuthKind::ApiKey,
        MEMBER_API_KEY.as_bytes(),
    )
    .await;
    (
        wrap_auth(router(state.clone()), admin_token),
        wrap_auth(router(state), member_token),
    )
}

pub async fn rebind_instance(server: &MockServer, state: &AppState) {
    state
        .auth
        .rebind_instance_and_create_session(
            &server.uri(),
            &admin_user(),
            AuthKind::ApiKey,
            TEST_API_KEY.as_bytes(),
            None,
            None,
        )
        .await
        .unwrap();
}

pub async fn member_app(server: &MockServer) -> axum::Router {
    let state = test_state(server).await;
    let token = seed_member_session(server, &state).await;
    wrap_auth(app::router(state), token)
}

pub async fn password_app(server: &MockServer) -> axum::Router {
    let state = test_state(server).await;
    let token = seed_session_as(server, &state, admin_user(), AuthKind::Password).await;
    wrap_auth(app::router(state), token)
}

pub fn wrap_auth(app: axum::Router, token: String) -> axum::Router {
    use axum::extract::Request;
    use axum::http::HeaderValue;
    use axum::middleware::{self, Next};
    app.layer(middleware::from_fn(move |mut req: Request, next: Next| {
        let cookie = format!("immich_edit_auth={token}");
        async move {
            if let Ok(v) = HeaderValue::from_str(&cookie) {
                req.headers_mut().insert("cookie", v);
            }
            if !req.headers().contains_key("host") {
                req.headers_mut()
                    .insert("host", HeaderValue::from_static("localhost"));
            }
            if !req.headers().contains_key("origin") {
                req.headers_mut()
                    .insert("origin", HeaderValue::from_static("http://localhost"));
            }
            next.run(req).await
        }
    }))
}
