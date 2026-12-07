use std::time::Instant;

use ml::catalog::Part;
use ml::{BakeParams, ModelKind, bake, catalog};

use super::{MaskResult, SegmentService, SegmentServiceError, luma_guide, unit_bytes};
use crate::config::MlRuntimeMode;
use crate::services::embedding_cache::EmbeddingKey;
use crate::services::model_store::{ModelPaths, ModelStoreError};
use crate::services::part_mask::PartScope;

mod cache;
mod gpu;
mod session;

pub use gpu::PartsGpu;
pub(super) use session::PartsSession;
use session::Scene;

#[derive(Default)]
pub struct PartsStatus {
    pub available: bool,
    pub ready: bool,
}

pub struct PartsReady {
    pub catalog_id: String,
    pub install: String,
    pub part: &'static Part,
    pub paths: ModelPaths,
}

pub struct PartsRequest {
    pub ready: PartsReady,
    pub scope: PartScope,
    pub scene: EmbeddingKey,
    pub rgb8: Vec<u8>,
    pub params: BakeParams,
}

impl SegmentService {
    pub fn can_use_gpu(&self) -> bool {
        matches!(self.mode, MlRuntimeMode::Auto | MlRuntimeMode::Gpu)
    }

    pub fn parts_gpu(&self) -> &PartsGpu {
        &self.parts_gpu
    }

    pub async fn parts_status(&self) -> PartsStatus {
        if !self.can_use_gpu() {
            return PartsStatus::default();
        }
        let install = match self.active_model(ModelKind::Parts).await {
            Some(catalog_id) => self.models.find_by_catalog(&catalog_id).await,
            None => Ok(None),
        };
        let meta = match install {
            Ok(Some(meta)) => meta,
            Ok(None) => {
                return PartsStatus {
                    available: true,
                    ready: false,
                };
            }
            Err(_) => return PartsStatus::default(),
        };
        let usable = self.parts_gpu.usable(&meta.id) != Some(false);
        PartsStatus {
            available: usable,
            ready: usable,
        }
    }

    pub async fn ready_for_parts(&self, class: &str) -> Result<PartsReady, SegmentServiceError> {
        let catalog_id = self.ready(ModelKind::Parts).await?;
        let part = catalog::part(class)
            .ok_or_else(|| SegmentServiceError::UnknownClass(class.to_owned()))?;
        let name = model_name(&catalog_id);
        if !self.can_use_gpu() {
            return Err(SegmentServiceError::NeedsGpu(name));
        }
        let missing = || SegmentServiceError::ModelMissing(ModelKind::Parts.as_str());
        let install = self
            .models
            .find_by_catalog(&catalog_id)
            .await?
            .ok_or_else(missing)?
            .id;
        let paths = match self.models.resolve_paths(&catalog_id).await {
            Ok(paths) => paths,
            Err(ModelStoreError::NotFound) => return Err(missing()),
            Err(err) => return Err(err.into()),
        };
        if self.parts_gpu.usable(&install) == Some(false) {
            return Err(SegmentServiceError::NeedsGpu(name));
        }
        Ok(PartsReady {
            catalog_id,
            install,
            part,
            paths,
        })
    }

    pub async fn generate_parts(
        &self,
        request: PartsRequest,
    ) -> Result<MaskResult, SegmentServiceError> {
        let _permit = self
            .permits
            .acquire()
            .await
            .ok_or(SegmentServiceError::Worker)?;

        let slot = self.parts.clone();
        let gpu = self.parts_gpu.clone();
        let idle = self.idle;
        let width = request.scene.width;
        let height = request.scene.height;
        let catalog_id = request.ready.catalog_id.clone();
        let part = request.ready.part;
        let started = Instant::now();

        let (bytes, prob, stats) = tokio::task::spawn_blocking(move || {
            let ready = &request.ready;
            let mut guard = slot.blocking_lock();
            let stale = guard
                .as_ref()
                .is_some_and(|s| s.install() != ready.install || s.used_at.elapsed() > idle);
            if stale {
                *guard = None;
            }
            if guard.is_none() {
                let name = model_name(&ready.catalog_id);
                let opened =
                    PartsSession::open(&ready.catalog_id, &ready.install, name, &ready.paths);
                match &opened {
                    Ok(_) => gpu.record(&ready.install, true),
                    Err(SegmentServiceError::NeedsGpu(_)) => gpu.record(&ready.install, false),
                    Err(_) => {}
                }
                *guard = Some(opened?);
            }
            let session = guard.as_mut().ok_or(SegmentServiceError::Worker)?;
            let scene = Scene::new(&request.scene, &request.rgb8);
            let (values, stats) = session.mask(&scene, ready.part, &request.scope)?;
            drop(guard);
            let guide = luma_guide(&request.rgb8);
            let bytes = bake(
                &values,
                &guide,
                width as usize,
                height as usize,
                request.params,
            );
            Ok::<_, SegmentServiceError>((bytes, unit_bytes(&values), stats))
        })
        .await
        .map_err(|_| SegmentServiceError::Worker)??;

        let elapsed_ms = started.elapsed().as_millis() as u64;
        tracing::info!(
            model = %catalog_id,
            part = part.id,
            encoded = stats.encoded,
            reused = stats.reused,
            decoded = stats.decoded,
            faces = stats.faces,
            width,
            height,
            elapsed_ms,
            "generated parts mask"
        );
        Ok(MaskResult {
            bytes,
            prob,
            width,
            height,
            backend: ml::Backend::WebGpu.as_str(),
            model_id: catalog_id,
            elapsed_ms,
        })
    }

    pub(super) async fn forget_parts(&self, catalog_id: &str) {
        let mut parts = self.parts.lock().await;
        if parts.as_ref().is_some_and(|s| s.catalog_id() == catalog_id) {
            *parts = None;
        }
        if catalog::find(catalog_id).is_none_or(|e| e.kind == ModelKind::Parts) {
            self.parts_gpu.forget();
        }
    }
}

fn model_name(catalog_id: &str) -> &'static str {
    catalog::find(catalog_id).map_or("This model", |entry| entry.name)
}
