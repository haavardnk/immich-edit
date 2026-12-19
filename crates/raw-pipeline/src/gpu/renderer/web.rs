use parking_lot::MutexGuard;
use wgpu::Buffer;

use super::GpuRenderer;
use super::display::DisplayFrame;
use super::masks::MaskAtlas;
use super::meta::MetaRequest;
use crate::PipelineResult;
use crate::edits::Edits;
use crate::frame::FrameMeta;
use crate::gpu::readback::{
    copy_texture_to_buffer, make_readback_buffer, read_r32float_as_f16_async,
};
use crate::gpu::resources::OutputTargets;
use crate::gpu::timer::RenderTimings;
use crate::hdr::GainPlane;
use crate::histogram::Histogram;
use crate::scopes::ScopeGrids;
use crate::timing::StageTiming;

pub struct DisplayMeta {
    pub dims: (u32, u32),
    pub source_dims: (u32, u32),
    pub histogram: Option<Histogram>,
    pub linear_histogram: Option<Histogram>,
    pub scopes: Option<ScopeGrids>,
    pub hdr_gain: Option<GainPlane>,
    pub timings: Vec<StageTiming>,
}

struct GainReadback {
    buffer: Buffer,
    meta: FrameMeta,
    edits: Edits,
}

pub struct SubmittedDisplay<'a> {
    renderer: &'a GpuRenderer,
    targets: MutexGuard<'a, Vec<OutputTargets>>,
    bins: MetaRequest,
    dims: (u32, u32),
    source_dims: (u32, u32),
    atlases: [Option<MaskAtlas>; 2],
    gain: Option<GainReadback>,
    timings: RenderTimings<'a>,
}

impl GpuRenderer {
    pub fn submit_display<'a>(&'a self, frame: DisplayFrame<'a>) -> SubmittedDisplay<'a> {
        let DisplayFrame {
            mut encoder,
            targets,
            slot,
            gain,
            follow,
            bins,
            dims,
            source_dims,
            atlases,
            timings,
            sharpen,
            scratch,
            retained,
        } = frame;
        let gain_readback = gain.as_ref().zip(follow).map(|(texture, (meta, edits))| {
            let buffer = make_readback_buffer(&self.ctx.device, dims.0, dims.1);
            copy_texture_to_buffer(&mut encoder, texture, &buffer, dims.0, dims.1);
            GainReadback {
                buffer,
                meta,
                edits,
            }
        });
        self.ctx.queue.submit(Some(encoder.finish()));
        drop((slot, gain, sharpen, scratch, retained));
        SubmittedDisplay {
            renderer: self,
            targets,
            bins,
            dims,
            source_dims,
            atlases,
            gain: gain_readback,
            timings,
        }
    }
}

impl SubmittedDisplay<'_> {
    #[expect(
        clippy::await_holding_lock,
        reason = "the frame owns its pooled targets until the bins are read, and the web pool refuses a second frame"
    )]
    pub async fn read_meta(self) -> PipelineResult<DisplayMeta> {
        let Self {
            renderer,
            targets,
            bins,
            dims,
            source_dims,
            atlases,
            gain,
            timings,
        } = self;
        let counts = renderer.read_meta_counts_async(&targets[0], bins).await?;
        let hdr_gain = match gain {
            Some(gain) => {
                let log2 = read_r32float_as_f16_async(&gain.buffer, dims.0, dims.1).await?;
                Some(GainPlane::followed(log2, dims, &gain.meta, &gain.edits))
            }
            None => None,
        };
        drop(targets);
        let [preview_atlas, layer_atlas] = atlases;
        renderer.release_mask_atlas(preview_atlas);
        renderer.release_mask_atlas(layer_atlas);
        let (histogram, linear_histogram) = counts.histograms();
        let scopes = counts.scopes(timings.clock());
        Ok(DisplayMeta {
            dims,
            source_dims,
            histogram,
            linear_histogram,
            scopes,
            hdr_gain,
            timings: timings.finish_async().await,
        })
    }
}
