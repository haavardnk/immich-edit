use std::sync::Arc;
use std::time::{Duration, Instant};

use ml::model::Activation;
use ml::runtime::SessionConfig;
use ml::{
    BakeParams, BoxPrompt, ClickPoint, ModelError, ModelKind, SamDecoder, SamEncoder, Segmenter,
    bake, catalog, refine_depth,
};
use tokio::sync::Mutex;

use crate::config::{Config, MlRuntimeMode};
use crate::services::embedding_cache::{EmbeddingCache, EmbeddingKey};
use crate::services::ml_runtime::{InferencePermits, runtime_mode};
use crate::services::model_store::{ModelStore, ModelStoreError};
use crate::services::part_mask::PartMaskError;
use crate::services::person_mask::PersonMaskError;

mod parts;
mod people;

pub use parts::{PartsGpu, PartsReady, PartsRequest, PartsStatus};

#[derive(Debug, thiserror::Error)]
pub enum SegmentServiceError {
    #[error("segmentation is disabled")]
    Disabled,
    #[error("no model installed for {0}")]
    ModelMissing(&'static str),
    #[error("model store: {0}")]
    Store(#[from] ModelStoreError),
    #[error("inference: {0}")]
    Inference(String),
    #[error("unknown mask class: {0}")]
    UnknownClass(String),
    #[error("{model} cannot find {class}")]
    UnsupportedClass { class: String, model: &'static str },
    #[error("People masks need the EoMT Scene model")]
    PeopleUnsupported,
    #[error(transparent)]
    Person(#[from] PersonMaskError),
    #[error("{0} needs a GPU")]
    NeedsGpu(&'static str),
    #[error(transparent)]
    Part(#[from] PartMaskError),
    #[error("worker crashed")]
    Worker,
}

#[derive(Debug, Clone)]
pub struct MaskResult {
    pub bytes: Vec<u8>,
    pub prob: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub backend: &'static str,
    pub model_id: String,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct ModelRun<T> {
    pub output: T,
    pub backend: &'static str,
    pub model_id: String,
    pub elapsed_ms: u64,
}

fn class_activation(catalog_id: &str, class: &str) -> Result<Activation, SegmentServiceError> {
    let unknown = || SegmentServiceError::UnknownClass(class.to_owned());
    let entry = catalog::find(catalog_id).ok_or_else(unknown)?;
    let labels = entry
        .input
        .image()
        .and_then(|spec| spec.labels)
        .ok_or_else(unknown)?;
    catalog::semantic_class(class).ok_or_else(unknown)?;
    let ids = catalog::semantic_ids(class, labels).ok_or_else(|| {
        SegmentServiceError::UnsupportedClass {
            class: class.to_owned(),
            model: entry.name,
        }
    })?;
    Ok(Activation::Classes { ids })
}

fn inference(err: ModelError) -> SegmentServiceError {
    SegmentServiceError::Inference(err.to_string())
}

fn mask_result(run: ModelRun<(Vec<u8>, Vec<u8>)>, width: u32, height: u32) -> MaskResult {
    let (bytes, prob) = run.output;
    MaskResult {
        bytes,
        prob,
        width,
        height,
        backend: run.backend,
        model_id: run.model_id,
        elapsed_ms: run.elapsed_ms,
    }
}

fn unit_bytes(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        .collect()
}

fn luma_guide(rgb8: &[u8]) -> Vec<f32> {
    rgb8.as_chunks::<3>()
        .0
        .iter()
        .map(|p| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0)
        .collect()
}

struct Loaded {
    catalog_id: String,
    segmenter: Segmenter,
    used_at: Instant,
}

struct LoadedSam {
    catalog_id: String,
    encoder: SamEncoder,
    decoder: SamDecoder,
    used_at: Instant,
}

#[derive(Clone)]
pub struct SegmentService {
    models: ModelStore,
    embeddings: EmbeddingCache,
    mode: MlRuntimeMode,
    max_edge: u32,
    idle: Duration,
    permits: InferencePermits,
    loaded: Arc<Mutex<Option<Loaded>>>,
    sam: Arc<Mutex<Option<LoadedSam>>>,
    parts: Arc<Mutex<Option<parts::PartsSession>>>,
    parts_gpu: PartsGpu,
}

impl SegmentService {
    pub fn new(
        config: &Config,
        models: ModelStore,
        embeddings: EmbeddingCache,
        permits: InferencePermits,
    ) -> Self {
        Self {
            models,
            embeddings,
            mode: config.ml_runtime,
            max_edge: config.ml_max_edge,
            idle: Duration::from_secs(config.ml_idle_secs),
            permits,
            loaded: Arc::new(Mutex::new(None)),
            sam: Arc::new(Mutex::new(None)),
            parts: Arc::new(Mutex::new(None)),
            parts_gpu: PartsGpu::default(),
        }
    }

    pub fn embeddings(&self) -> &EmbeddingCache {
        &self.embeddings
    }

    pub fn enabled(&self) -> bool {
        self.mode != MlRuntimeMode::Off
    }

    pub fn max_edge(&self) -> u32 {
        self.max_edge
    }

    pub async fn active_model(&self, kind: ModelKind) -> Option<String> {
        self.resolve(kind).await.ok()
    }

    pub async fn ready(&self, kind: ModelKind) -> Result<String, SegmentServiceError> {
        if !self.enabled() {
            return Err(SegmentServiceError::Disabled);
        }
        self.resolve(kind).await
    }

    pub async fn ready_for_class(
        &self,
        kind: ModelKind,
        class: Option<&str>,
    ) -> Result<String, SegmentServiceError> {
        let catalog_id = self.ready(kind).await?;
        if let Some(class) = class {
            class_activation(&catalog_id, class)?;
        }
        Ok(catalog_id)
    }

    async fn resolve(&self, kind: ModelKind) -> Result<String, SegmentServiceError> {
        self.models
            .resolve_installed(kind)
            .await?
            .ok_or(SegmentServiceError::ModelMissing(kind.as_str()))
    }

    pub async fn generate(
        &self,
        kind: ModelKind,
        rgb8: Vec<u8>,
        width: u32,
        height: u32,
        params: BakeParams,
        class: Option<String>,
    ) -> Result<MaskResult, SegmentServiceError> {
        let run = self
            .run_image_model(kind, class, rgb8, (width, height), move |values, guide| {
                let bytes = bake(values, guide, width as usize, height as usize, params);
                (bytes, unit_bytes(values))
            })
            .await?;
        Ok(mask_result(run, width, height))
    }

    pub async fn depth(
        &self,
        rgb8: Vec<u8>,
        width: u32,
        height: u32,
    ) -> Result<ModelRun<Vec<u8>>, SegmentServiceError> {
        self.run_image_model(
            ModelKind::Depth,
            None,
            rgb8,
            (width, height),
            move |values, guide| {
                unit_bytes(&refine_depth(
                    values,
                    guide,
                    width as usize,
                    height as usize,
                ))
            },
        )
        .await
    }

    async fn run_image_model<T, F>(
        &self,
        kind: ModelKind,
        class: Option<String>,
        rgb8: Vec<u8>,
        (width, height): (u32, u32),
        finish: F,
    ) -> Result<ModelRun<T>, SegmentServiceError>
    where
        T: Send + 'static,
        F: FnOnce(&[f32], &[f32]) -> T + Send + 'static,
    {
        let catalog_id = self.ready(kind).await?;
        let activation = match &class {
            Some(id) => Some(class_activation(&catalog_id, id)?),
            None => None,
        };
        self.run_segmenter(
            kind,
            catalog_id,
            rgb8,
            (width, height),
            move |segmenter, rgb8| {
                let activation = activation.unwrap_or(segmenter.spec().activation);
                segmenter
                    .run_with(rgb8, width, height, activation)
                    .map(|mask| mask.values)
            },
            move |values, guide| Ok(finish(&values, guide)),
        )
        .await
    }

    async fn run_segmenter<V, T, I, F>(
        &self,
        kind: ModelKind,
        catalog_id: String,
        rgb8: Vec<u8>,
        (width, height): (u32, u32),
        infer: I,
        finish: F,
    ) -> Result<ModelRun<T>, SegmentServiceError>
    where
        T: Send + 'static,
        I: FnOnce(&mut Segmenter, &[u8]) -> Result<V, ModelError> + Send + 'static,
        F: FnOnce(V, &[f32]) -> Result<T, SegmentServiceError> + Send + 'static,
    {
        let path = self.models.resolve_path(&catalog_id).await?;
        let spec = catalog::find(&catalog_id)
            .and_then(|entry| entry.input.image())
            .ok_or(SegmentServiceError::ModelMissing(kind.as_str()))?
            .clone();

        let _permit = self
            .permits
            .acquire()
            .await
            .ok_or(SegmentServiceError::Worker)?;

        let slot = self.loaded.clone();
        let mode = runtime_mode(self.mode);
        let idle = self.idle;
        let id_for_task = catalog_id.clone();

        let started = Instant::now();
        let (output, backend) = tokio::task::spawn_blocking(move || {
            let mut guard = slot.blocking_lock();
            let stale = guard
                .as_ref()
                .is_some_and(|l| l.catalog_id != id_for_task || l.used_at.elapsed() > idle);
            if stale {
                *guard = None;
            }
            if guard.is_none() {
                let segmenter = Segmenter::open(&path, spec, mode, &SessionConfig::default())
                    .map_err(inference)?;
                *guard = Some(Loaded {
                    catalog_id: id_for_task.clone(),
                    segmenter,
                    used_at: Instant::now(),
                });
            }
            let loaded = guard.as_mut().ok_or(SegmentServiceError::Worker)?;
            let raw = infer(&mut loaded.segmenter, &rgb8).map_err(inference)?;
            loaded.used_at = Instant::now();
            let backend = loaded.segmenter.backend().as_str();
            drop(guard);
            let guide = luma_guide(&rgb8);
            Ok::<(T, &'static str), SegmentServiceError>((finish(raw, &guide)?, backend))
        })
        .await
        .map_err(|_| SegmentServiceError::Worker)??;

        let run = ModelRun {
            output,
            backend,
            model_id: catalog_id,
            elapsed_ms: started.elapsed().as_millis() as u64,
        };
        tracing::info!(
            model = %run.model_id,
            kind = kind.as_str(),
            backend = run.backend,
            width,
            height,
            elapsed_ms = run.elapsed_ms,
            "ran image model"
        );
        Ok(run)
    }

    pub async fn rebake(
        &self,
        prob: Vec<u8>,
        rgb8: Vec<u8>,
        width: u32,
        height: u32,
        params: BakeParams,
    ) -> Result<Vec<u8>, SegmentServiceError> {
        tokio::task::spawn_blocking(move || {
            let values: Vec<f32> = prob.iter().map(|v| *v as f32 / 255.0).collect();
            let guide = luma_guide(&rgb8);
            bake(&values, &guide, width as usize, height as usize, params)
        })
        .await
        .map_err(|_| SegmentServiceError::Worker)
    }

    pub async fn click(
        &self,
        key: EmbeddingKey,
        rgb8: Vec<u8>,
        points: Vec<ClickPoint>,
        bbox: Option<BoxPrompt>,
        params: BakeParams,
    ) -> Result<MaskResult, SegmentServiceError> {
        if !self.enabled() {
            return Err(SegmentServiceError::Disabled);
        }
        if points.is_empty() && bbox.is_none() {
            return Err(SegmentServiceError::Inference("no points given".into()));
        }
        let catalog_id = self.resolve(ModelKind::Click).await?;
        let paths = self.models.resolve_paths(&catalog_id).await?;
        let encoder_path = paths.model;
        let decoder_path = paths
            .extra
            .into_iter()
            .next()
            .ok_or(SegmentServiceError::ModelMissing("click"))?;

        let _permit = self
            .permits
            .acquire()
            .await
            .ok_or(SegmentServiceError::Worker)?;

        let width = key.width;
        let height = key.height;
        let cached = self.embeddings.get(&key).await;

        let slot = self.sam.clone();
        let mode = runtime_mode(self.mode);
        let idle = self.idle;
        let id_for_task = catalog_id.clone();
        let started = Instant::now();

        let (bytes, prob, backend, embedding, fresh) = tokio::task::spawn_blocking(move || {
            let mut guard = slot.blocking_lock();
            let stale = guard
                .as_ref()
                .is_some_and(|l| l.catalog_id != id_for_task || l.used_at.elapsed() > idle);
            if stale {
                *guard = None;
            }
            if guard.is_none() {
                let config = SessionConfig::default();
                let encoder = SamEncoder::open(&encoder_path, mode, &config)
                    .map_err(|e| SegmentServiceError::Inference(e.to_string()))?;
                let decoder = SamDecoder::open(&decoder_path, mode, &config)
                    .map_err(|e| SegmentServiceError::Inference(e.to_string()))?;
                *guard = Some(LoadedSam {
                    catalog_id: id_for_task.clone(),
                    encoder,
                    decoder,
                    used_at: Instant::now(),
                });
            }
            let loaded = guard.as_mut().ok_or(SegmentServiceError::Worker)?;

            let fresh = cached.is_none();
            let embedding = match cached {
                Some(e) => e,
                None => Arc::new(
                    loaded
                        .encoder
                        .encode(&rgb8, width, height)
                        .map_err(|e| SegmentServiceError::Inference(e.to_string()))?,
                ),
            };
            let mask = loaded
                .decoder
                .decode_with(&embedding, &points, bbox)
                .map_err(|e| SegmentServiceError::Inference(e.to_string()))?;
            loaded.used_at = Instant::now();
            let backend = loaded.decoder.backend().as_str();
            drop(guard);

            if mask.width != width as usize || mask.height != height as usize {
                return Err(SegmentServiceError::Inference(format!(
                    "decoder returned {}x{}, expected {width}x{height}",
                    mask.width, mask.height
                )));
            }
            let guide = luma_guide(&rgb8);
            let bytes = bake(
                &mask.values,
                &guide,
                width as usize,
                height as usize,
                params,
            );
            let prob = unit_bytes(&mask.values);
            Ok::<_, SegmentServiceError>((bytes, prob, backend, embedding, fresh))
        })
        .await
        .map_err(|_| SegmentServiceError::Worker)??;

        if fresh {
            self.embeddings
                .put(key, Arc::unwrap_or_clone(embedding))
                .await;
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        tracing::info!(
            model = %catalog_id,
            backend,
            elapsed_ms,
            encoded = fresh,
            "clicked mask"
        );

        Ok(MaskResult {
            bytes,
            prob,
            width,
            height,
            backend,
            model_id: catalog_id,
            elapsed_ms,
        })
    }

    pub async fn release_idle(&self) {
        {
            let mut loaded = self.loaded.lock().await;
            if loaded
                .as_ref()
                .is_some_and(|l| l.used_at.elapsed() > self.idle)
            {
                *loaded = None;
            }
        }
        let sam_expired = {
            let mut sam = self.sam.lock().await;
            let expired = sam
                .as_ref()
                .is_some_and(|l| l.used_at.elapsed() > self.idle);
            if expired {
                *sam = None;
            }
            expired
        };
        if sam_expired {
            self.embeddings.clear_memory().await;
        }
        if let Ok(mut parts) = self.parts.try_lock()
            && parts
                .as_ref()
                .is_some_and(|p| p.used_at.elapsed() > self.idle)
        {
            *parts = None;
        }
    }

    pub async fn forget_model(&self, catalog_id: &str) {
        {
            let mut loaded = self.loaded.lock().await;
            if loaded.as_ref().is_some_and(|l| l.catalog_id == catalog_id) {
                *loaded = None;
            }
        }
        let sam_dropped = {
            let mut sam = self.sam.lock().await;
            let matches = sam.as_ref().is_some_and(|l| l.catalog_id == catalog_id);
            if matches {
                *sam = None;
            }
            matches
        };
        if sam_dropped {
            self.embeddings.clear_memory().await;
        }
        self.forget_parts(catalog_id).await;
    }
}
