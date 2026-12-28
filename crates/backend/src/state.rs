use std::sync::Arc;

use uuid::Uuid;

use crate::config::Config;
use crate::services::asset_counts::AssetCountCache;
use crate::services::auth_store::AuthStore;
use crate::services::crypto::InstanceCrypto;
use crate::services::dcp_store::{BundleSync, DcpStore};
#[cfg(feature = "ml")]
use crate::services::denoise::DenoiseService;
use crate::services::denoise_store::DenoiseStore;
use crate::services::edited_thumb::EditedThumbService;
use crate::services::edits_store::EditsStore;
#[cfg(feature = "ml")]
use crate::services::embedding_cache::EmbeddingCache;
use crate::services::hdr_scan::HdrScanner;
use crate::services::immich_capabilities::CapabilityCache;
use crate::services::imports::{ImportStaging, ImportStore};
use crate::services::instance_store::InstanceStore;
use crate::services::job_store::JobStore;
use crate::services::keyed_lock::KeyedLocks;
use crate::services::libraries::{Libraries, LibraryStore};
use crate::services::login_limiter::LoginLimiter;
use crate::services::lut_store::LutStore;
use crate::services::map::MapService;
#[cfg(feature = "ml")]
use crate::services::ml_runtime::InferencePermits;
#[cfg(feature = "ml")]
use crate::services::model_install::ModelInstaller;
#[cfg(feature = "ml")]
use crate::services::model_store::ModelStore;
use crate::services::oauth_providers::ProviderCache;
use crate::services::owner_window::OwnerWindow;
use crate::services::preview_meta::PreviewMetaStore;
use crate::services::preview_scopes::PreviewScopeStore;
use crate::services::raster_store::RasterStore;
use crate::services::render::{DenoiseInputs, RenderCacheOptions, RenderService};
use crate::services::render_queue::RenderQueue;
use crate::services::search::SearchCaches;
use crate::services::search::filter::Scope;
#[cfg(feature = "ml")]
use crate::services::segment::SegmentService;
use crate::services::watermark_store::WatermarkStore;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub crypto: Arc<InstanceCrypto>,
    pub instance: InstanceStore,
    pub auth: AuthStore,
    pub login_limiter: Arc<LoginLimiter>,
    pub client_log_limiter: Arc<OwnerWindow>,
    pub providers: ProviderCache,
    pub capabilities: CapabilityCache,
    pub edits: EditsStore,
    pub jobs: JobStore,
    pub imports: ImportStaging,
    pub libraries: Libraries,
    pub render: RenderService,
    pub queue: RenderQueue,
    pub preview_meta: PreviewMetaStore,
    pub preview_scopes: PreviewScopeStore,
    pub edited_thumb: EditedThumbService,
    pub hdr_scan: HdrScanner,
    pub rasters: RasterStore,
    pub luts: LutStore,
    pub watermarks: WatermarkStore,
    pub dcp: DcpStore,
    #[cfg(feature = "ml")]
    pub models: ModelStore,
    #[cfg(feature = "ml")]
    pub installs: ModelInstaller,
    #[cfg(feature = "ml")]
    pub segment: SegmentService,
    #[cfg(feature = "ml")]
    pub denoise: DenoiseService,
    pub tag_counts: AssetCountCache,
    pub people_counts: AssetCountCache,
    pub search_caches: SearchCaches,
    pub map: MapService,
    pub stack_locks: KeyedLocks<(Uuid, Uuid)>,
    pub export_output_locks: KeyedLocks<(Uuid, String, String)>,
}

impl AppState {
    pub async fn new(config: Config) -> anyhow::Result<Self> {
        if let Some(parent) = std::path::Path::new(&config.data_dir).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::create_dir_all(&config.data_dir).ok();
        std::fs::create_dir_all(&config.cache_dir).ok();
        let edits = EditsStore::connect(&config.database_url)
            .await
            .map_err(|e| anyhow::anyhow!("edits store: {e}"))?;
        let pinned_rasters = edits
            .rebuild_raster_refs()
            .await
            .map_err(|e| anyhow::anyhow!("raster refs: {e}"))?;
        tracing::debug!(count = pinned_rasters, "rebuilt mask raster references");
        let instance = InstanceStore::new(edits.pool());
        let has_secrets = instance.has_encrypted_secrets().await.unwrap_or(false);
        let key_path = std::path::Path::new(&config.data_dir).join("instance.key");
        let crypto = Arc::new(
            InstanceCrypto::load_or_create(&key_path, has_secrets)
                .map_err(|e| anyhow::anyhow!("instance key: {e}"))?,
        );
        let auth = AuthStore::new(edits.pool(), crypto.clone());
        let login_limiter = Arc::new(LoginLimiter::new());
        let jobs = JobStore::new(edits.pool(), crypto.clone());
        let imports = ImportStaging::new(
            &config.data_dir,
            config.import_staging_gb.saturating_mul(1024 * 1024 * 1024),
            ImportStore::new(edits.pool()),
        )
        .map_err(|e| anyhow::anyhow!("import staging: {e}"))?;
        let libraries = Libraries::new(
            LibraryStore::new(edits.pool()),
            config.library_path_map.clone(),
            config.data_dir.clone(),
        );
        let migrated = crate::services::raster_store::migrate_legacy_layout(&config.data_dir)
            .map_err(|e| anyhow::anyhow!("raster migration: {e}"))?;
        if migrated > 0 {
            tracing::info!(
                count = migrated,
                "migrated mask rasters out of the cache directory"
            );
        }
        let rasters = RasterStore::new(&config.data_dir, config.mask_cache_mb, edits.pool())
            .await
            .map_err(|e| anyhow::anyhow!("raster store: {e}"))?;
        let luts = LutStore::new(edits.pool(), std::path::Path::new(&config.data_dir))
            .map_err(|e| anyhow::anyhow!("lut store: {e}"))?;
        let watermarks = WatermarkStore::new(edits.pool(), std::path::Path::new(&config.data_dir))
            .map_err(|e| anyhow::anyhow!("watermark store: {e}"))?;
        let dcp = DcpStore::new(edits.pool(), std::path::Path::new(&config.data_dir))
            .map_err(|e| anyhow::anyhow!("dcp store: {e}"))?;
        let dcp_dir = std::env::var("DCP_DIR").unwrap_or_else(|_| "./assets/dcp".into());
        let dcp_dir_path = std::path::Path::new(&dcp_dir);
        if !dcp_dir_path.exists() {
            tracing::warn!(dir = %dcp_dir, "DCP_DIR not found; no bundled camera profiles will be imported");
        }
        let bundle = dcp
            .sync_bundled(dcp_dir_path)
            .await
            .map_err(|e| anyhow::anyhow!("dcp bundle import: {e}"))?;
        if bundle != BundleSync::default() {
            tracing::info!(
                imported = bundle.imported,
                retired = bundle.retired,
                restored = bundle.restored,
                "synced bundled dcp profiles"
            );
        }
        #[cfg(feature = "ml")]
        let models = ModelStore::new(edits.pool(), std::path::Path::new(&config.data_dir))
            .map_err(|e| anyhow::anyhow!("model store: {e}"))?;
        #[cfg(feature = "ml")]
        for id in models
            .prune_retired()
            .await
            .map_err(|e| anyhow::anyhow!("model prune: {e}"))?
        {
            tracing::info!(model = %id, "removed a model that left the catalog");
        }
        let denoise_store = DenoiseStore::new(
            std::path::Path::new(&config.cache_dir),
            config.denoise_cache_mb,
        )
        .map_err(|e| anyhow::anyhow!("denoise cache: {e}"))?;
        #[cfg(feature = "ml")]
        let denoise_inputs = DenoiseInputs::new(denoise_store, models.clone());
        #[cfg(not(feature = "ml"))]
        let denoise_inputs = DenoiseInputs::new(denoise_store);
        let render = RenderService::new(
            RenderCacheOptions {
                raw_frame_cache_mb: config.raw_frame_cache_mb,
                quality_frame_cache_mb: config.quality_frame_cache_mb,
                gpu_texture_cache_mb: config.gpu_texture_cache_mb,
                gpu_memory_budget_mb: config.gpu_memory_budget_mb,
            },
            config.renderer,
            config.gpu_timestamps,
            rasters.clone(),
            luts.clone(),
            dcp.clone(),
            denoise_inputs,
        );
        let instance_cfg = instance
            .get()
            .await
            .map_err(|e| anyhow::anyhow!("instance config: {e}"))?;
        render.set_lens_auto(instance_cfg.lens_auto);
        let queue = RenderQueue::new(config.render_max_concurrency, config.thumb_max_concurrency);
        let edited_thumb = EditedThumbService::new(&config.cache_dir, queue.clone())
            .map_err(|e| anyhow::anyhow!("edited thumb cache: {e}"))?;
        #[cfg(feature = "ml")]
        let installs = ModelInstaller::new(models.clone());
        #[cfg(feature = "ml")]
        let embeddings = EmbeddingCache::new(
            std::path::Path::new(&config.cache_dir),
            config.embedding_cache_mb,
        )?;
        #[cfg(feature = "ml")]
        let inference = InferencePermits::new(config.ml_max_concurrency);
        #[cfg(feature = "ml")]
        let segment = SegmentService::new(&config, models.clone(), embeddings, inference.clone());
        #[cfg(feature = "ml")]
        let denoise = DenoiseService::new(&config, render.clone(), models.clone(), inference);
        Ok(Self {
            config: Arc::new(config),
            crypto,
            instance,
            auth,
            login_limiter,
            client_log_limiter: Arc::new(crate::routes::client_log::report_window()),
            providers: ProviderCache::new(),
            capabilities: CapabilityCache::new(),
            edits,
            jobs,
            imports,
            libraries,
            render,
            queue,
            preview_meta: PreviewMetaStore::new(),
            preview_scopes: PreviewScopeStore::new(),
            edited_thumb,
            hdr_scan: HdrScanner::default(),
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
            map: MapService::new(instance_cfg.map.clone()),
            stack_locks: KeyedLocks::default(),
            export_output_locks: KeyedLocks::default(),
        })
    }
}
