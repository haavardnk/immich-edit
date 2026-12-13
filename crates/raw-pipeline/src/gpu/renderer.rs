use std::num::NonZeroUsize;
use std::sync::Arc;

use parking_lot::Mutex;
use wgpu::{Texture, TextureUsages};

use crate::PipelineError;
use crate::PipelineResult;
use crate::edits::Edits;
use crate::frame::RenderOptions;
#[cfg(feature = "native")]
use crate::frame::{RawFrame, RenderedImage};

use super::budget::GpuBudget;
use super::context::GpuContext;
use super::display_depth::DisplayDepth;
use super::memory::GpuMemory;
use super::passes::GpuPasses;
use super::resources::{OutputTargets, SharpenTargets};
#[cfg(feature = "native")]
use super::source::RenderSource;
use super::texture::{texture_2d, write_texture_2d};
use super::texture_pool::TexturePool;
#[cfg(feature = "native")]
use super::timer::RenderTimings;
use super::uniform_pool::UniformPool;
#[cfg(feature = "native")]
use crate::tile::{TilePlan, TilingReport};

#[cfg(feature = "native")]
mod cache_keys;
mod dcp;
#[cfg(feature = "native")]
mod demosaic;
mod detail;
mod display;
#[cfg(feature = "native")]
mod display_tiles;
mod effects;
mod errors;
mod geometry;
mod hdr;
mod lut;
mod mask_weight_image;
mod masks;
mod meta;
mod mipgen;
mod options;
#[cfg(feature = "native")]
mod output;
mod pools;
mod process;
mod resample;
#[cfg(feature = "native")]
mod retained;
#[cfg(feature = "native")]
mod retouch;
#[cfg(feature = "native")]
mod sensor_stage;
mod source_io;
#[cfg(feature = "native")]
mod stage_cache;
#[cfg(all(test, feature = "native"))]
mod test_frame;
#[cfg(feature = "native")]
mod tile_plan;
mod uniform;
#[cfg(feature = "native")]
mod upload;
#[cfg(feature = "web")]
mod web;
#[cfg(feature = "native")]
mod working_set;

#[cfg(feature = "native")]
use crate::admission::{Admission, HostMemory};
pub use display::DisplayFrame;
pub(in crate::gpu) use display::GlobalContext;
#[cfg(feature = "native")]
use display::{DisplayRequest, OutputShape};
pub use options::GpuRendererOptions;
pub use pools::GpuPoolStats;
#[cfg(feature = "native")]
use retained::GpuRetention;
#[cfg(feature = "native")]
use sensor_stage::{SensorCaches, SensorFrame, SensorJob, SensorShape, SourcePlan};
#[cfg(feature = "native")]
use stage_cache::Stage;
#[cfg(feature = "web")]
pub use web::DisplayMeta;
#[cfg(feature = "native")]
pub use working_set::WorkingBytes;

fn display_depth(opts: &RenderOptions) -> DisplayDepth {
    if opts.gamut_warn
        || opts.clip_warn
        || matches!(
            opts.preview_mode,
            crate::frame::PreviewMode::MaskWeight { .. }
        )
    {
        return DisplayDepth::Eight;
    }
    DisplayDepth::from_bits(opts.display_bit_depth())
}

fn compose_edits(edits: &Edits, options: &RenderOptions) -> Edits {
    let mut composed = edits.clamped();
    composed.geometry.crop = crate::geom::compose_roi(composed.geometry.crop, options.roi);
    composed
}

fn presence_display(edits: &Edits) -> bool {
    let b = &edits.basic;
    let masked_presence = edits
        .masks
        .iter()
        .filter(|l| l.is_effective())
        .any(|l| l.edits.texture.is_some() || l.edits.clarity.is_some());
    b.texture != 0.0
        || b.clarity != 0.0
        || b.dehaze != 0.0
        || edits.lens_blur.active()
        || crate::ops::presence::has_shadows(edits)
        || masked_presence
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderPlan {
    Fast,
    Presence,
}

impl RenderPlan {
    #[cfg(feature = "native")]
    pub fn select(edits: &Edits, frame: &RawFrame) -> Self {
        let d = &edits.detail;
        if presence_display(edits)
            || d.luma_nr_active()
            || d.color_nr_active()
            || crate::ops::capture_sharpen::frame_sigma(frame, edits, 1).is_some()
            || edits.retouch_active()
        {
            Self::Presence
        } else {
            Self::Fast
        }
    }
}

pub struct GpuRenderer {
    ctx: Arc<GpuContext>,
    passes: Arc<GpuPasses>,
    #[cfg(feature = "native")]
    sensor: Arc<SensorCaches>,
    lut_tex_cache: Mutex<lru::LruCache<u64, Arc<lut::LutTextures>>>,
    huesat_tex_cache: Mutex<lru::LruCache<u64, Arc<Texture>>>,
    atlas_cache: Mutex<lru::LruCache<String, Arc<Vec<u8>>>>,
    depth_tex_cache: Mutex<lru::LruCache<String, Arc<Texture>>>,
    atlas_pool: Mutex<Vec<masks::MaskAtlas>>,
    atlas_allocs: std::sync::atomic::AtomicU64,
    atlas_uploads: std::sync::atomic::AtomicU64,
    texture_pool: Arc<TexturePool>,
    uniform_pool: Arc<UniformPool>,
    output_pool: Arc<Mutex<Vec<OutputTargets>>>,
    sharpen_pool: Arc<Mutex<Vec<SharpenTargets>>>,
    dummy_texture: Texture,
    memory: GpuMemory,
    #[cfg(feature = "native")]
    admission: Admission,
    #[cfg(feature = "native")]
    host: HostMemory,
    #[cfg(feature = "native")]
    retention: Arc<GpuRetention>,
    #[cfg(feature = "native")]
    tiles: Option<TilePlan>,
}

const LUT_TEX_CACHE_ITEMS: usize = 4;
const HUESAT_TEX_CACHE_ITEMS: usize = 4;
const ATLAS_CACHE_ITEMS: usize = 32;
const DEPTH_TEX_CACHE_ITEMS: usize = 4;
const ATLAS_POOL_ITEMS: usize = 2;
const TEXTURE_POOL_CAP_PER_KEY: usize = 4;
const UNIFORM_POOL_CAP_PER_SIZE: usize = 8;

impl GpuRenderer {
    #[cfg(feature = "native")]
    pub fn new() -> PipelineResult<Self> {
        Self::with_options(GpuRendererOptions::default())
    }

    #[cfg(feature = "native")]
    pub fn with_options(options: GpuRendererOptions) -> PipelineResult<Self> {
        pollster::block_on(Self::new_async(options))
    }

    pub async fn new_async(options: GpuRendererOptions) -> PipelineResult<Self> {
        let ctx = GpuContext::new_async(options.timestamps).await?;
        let scope = ctx.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let passes = Arc::new(GpuPasses::new(&ctx));
        let dummy_texture = make_dummy_texture(&ctx);
        if let Some(err) = scope.pop().await {
            return Err(PipelineError::Unsupported(format!("gpu pipelines: {err}")));
        }
        #[cfg(feature = "native")]
        if let Some(err) = ctx.take_uncaptured_error() {
            return Err(PipelineError::Unsupported(format!("gpu pipelines: {err}")));
        }
        let budget_bytes = options.memory_budget(ctx.memory);
        let memory = GpuMemory {
            device: ctx.memory,
            host_budget_bytes: options.host_budget(),
            budget_bytes,
            texture_cache_bytes: options.texture_cache_bytes(budget_bytes),
        };
        let budget = GpuBudget::new(memory.texture_cache_bytes);
        let texture_pool = TexturePool::new(TEXTURE_POOL_CAP_PER_KEY, budget.clone());
        let output_pool = Arc::default();
        let sharpen_pool = Arc::default();
        #[cfg(feature = "native")]
        let retention = Arc::new(GpuRetention {
            texture_pool: texture_pool.clone(),
            sensor: Arc::new(SensorCaches::new(budget, texture_pool.clone())),
            output_pool: Arc::clone(&output_pool),
            sharpen_pool: Arc::clone(&sharpen_pool),
            unified: ctx.memory.is_some_and(|memory| memory.unified),
        });
        #[cfg(feature = "native")]
        options.host.register(retention.clone());
        Ok(Self {
            ctx,
            passes,
            #[cfg(feature = "native")]
            sensor: retention.sensor.clone(),
            lut_tex_cache: Mutex::new(lru::LruCache::new(
                NonZeroUsize::new(LUT_TEX_CACHE_ITEMS).expect("nonzero"),
            )),
            huesat_tex_cache: Mutex::new(lru::LruCache::new(
                NonZeroUsize::new(HUESAT_TEX_CACHE_ITEMS).expect("nonzero"),
            )),
            atlas_cache: Mutex::new(lru::LruCache::new(
                NonZeroUsize::new(ATLAS_CACHE_ITEMS).expect("nonzero"),
            )),
            depth_tex_cache: Mutex::new(lru::LruCache::new(
                NonZeroUsize::new(DEPTH_TEX_CACHE_ITEMS).expect("nonzero"),
            )),
            atlas_pool: Mutex::new(Vec::new()),
            atlas_allocs: std::sync::atomic::AtomicU64::new(0),
            atlas_uploads: std::sync::atomic::AtomicU64::new(0),
            texture_pool,
            uniform_pool: UniformPool::new(UNIFORM_POOL_CAP_PER_SIZE),
            output_pool,
            sharpen_pool,
            dummy_texture,
            memory,
            #[cfg(feature = "native")]
            admission: Admission::new("gpu memory", budget_bytes),
            #[cfg(feature = "native")]
            host: options.host,
            #[cfg(feature = "native")]
            retention,
            #[cfg(feature = "native")]
            tiles: options.tiles,
        })
    }

    pub fn adapter_label(&self) -> String {
        self.ctx.adapter_label()
    }

    pub fn context(&self) -> &GpuContext {
        &self.ctx
    }

    pub fn is_software_adapter(&self) -> bool {
        self.ctx.is_software()
    }

    pub fn gpu_timestamps(&self) -> bool {
        self.ctx.timestamps
    }

    pub fn is_lost(&self) -> bool {
        self.ctx.is_lost()
    }

    pub fn memory(&self) -> GpuMemory {
        GpuMemory {
            #[cfg(feature = "native")]
            budget_bytes: self.admission.budget(),
            ..self.memory
        }
    }

    pub fn mask_atlas_allocations(&self) -> u64 {
        self.atlas_allocs.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn mask_atlas_uploads(&self) -> u64 {
        self.atlas_uploads
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(feature = "native")]
    pub fn render<'s>(
        &self,
        source: impl Into<RenderSource<'s>>,
        edits: &Edits,
        options: &RenderOptions,
    ) -> PipelineResult<RenderedImage> {
        self.render_with_cancel(source, edits, options, None)
    }

    #[cfg(feature = "native")]
    pub fn render_with_cancel<'s>(
        &self,
        source: impl Into<RenderSource<'s>>,
        edits: &Edits,
        options: &RenderOptions,
        cancel: Option<&crate::cancel::CancelToken>,
    ) -> PipelineResult<RenderedImage> {
        let source = source.into();
        let composed = compose_edits(edits, options);
        let raw = match source {
            RenderSource::Raw(frame) => Some((frame, SourcePlan::for_render(&composed, frame))),
            RenderSource::Linear(_) => None,
        };
        self.run_planned(
            raw,
            &composed,
            options,
            |tiles| self.estimate_render(source, edits, options, tiles),
            |tiles| self.render_planned(source, &composed, options, tiles, cancel),
            cancel,
        )
    }

    #[cfg(feature = "native")]
    fn render_planned(
        &self,
        source: RenderSource<'_>,
        edits: &Edits,
        options: &RenderOptions,
        tiles: TilePlan,
        cancel: Option<&crate::cancel::CancelToken>,
    ) -> PipelineResult<RenderedImage> {
        pollster::block_on(self.guarded(async {
            crate::cancel::check(cancel)?;
            let timings = RenderTimings::new(&self.ctx);
            let sensed;
            let (linear, tiling) = match (source, tiles) {
                (RenderSource::Raw(frame), TilePlan::DisplayTiled { edge, held }) => {
                    let tiles = (edge, held);
                    return self
                        .render_display_tiled(frame, edits, options, tiles, timings, cancel);
                }
                (RenderSource::Raw(frame), _) => {
                    let plan = SourcePlan::for_render(edits, frame);
                    let job = SensorJob::new(frame, edits, options, plan, tiles, &timings, cancel)?;
                    sensed = self.sensor_stage(&job)?;
                    (&sensed, job.tiling())
                }
                (RenderSource::Linear(linear), _) => (linear, TilingReport::SINGLE_PASS),
            };
            let full = linear.extent().full;
            let request = DisplayRequest {
                source: linear,
                edits,
                opts: options,
                shape: OutputShape::new(&linear.meta, edits, options.max_edge, full),
                context: linear.context.as_deref(),
            };
            let display = self.display_chain(request, timings, cancel)?;
            self.read_display(display, cancel)?.into_rendered(
                options,
                edits,
                source.meta().is_raw,
                tiling,
                cancel,
            )
        }))
    }
}

fn make_dummy_texture(ctx: &GpuContext) -> Texture {
    let bytes_per_texel = ctx.linear_format.block_copy_size(None).unwrap_or(8);
    let tex = texture_2d(
        &ctx.device,
        "dummy",
        ctx.linear_format,
        (1, 1),
        1,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    write_texture_2d(
        &ctx.queue,
        &tex,
        &vec![0u8; bytes_per_texel as usize],
        bytes_per_texel,
        (1, 1),
    );
    tex
}
