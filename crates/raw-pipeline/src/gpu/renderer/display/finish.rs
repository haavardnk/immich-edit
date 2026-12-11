use parking_lot::MutexGuard;
use wgpu::CommandEncoder;

use super::DisplayTarget;
use crate::PipelineResult;
use crate::edits::Edits;
use crate::frame::{OutputColorSpace, PreviewMode, RenderOptions};
use crate::gpu::renderer::lut::active_lut;
use crate::gpu::renderer::masks::{MaskStageOutput, Retained};
use crate::gpu::renderer::{GpuRenderer, pools};
use crate::gpu::resources::{OutputTargets, SharpenTargets};
use crate::gpu::texture_pool::PooledTexture;
use crate::ops::ResolvedDcp;

pub(in crate::gpu::renderer) struct FinishStage<'s> {
    pub edits: &'s Edits,
    pub opts: &'s RenderOptions,
    pub target: &'s OutputTargets,
    pub display: DisplayTarget<'s>,
    pub dcp: Option<&'s ResolvedDcp>,
    pub masks: &'s MaskStageOutput,
}

impl GpuRenderer {
    pub(super) fn encode_finish<'a>(
        &'a self,
        encoder: &mut CommandEncoder,
        stage: FinishStage<'_>,
        scratch: &mut Vec<PooledTexture>,
        retained: &mut Retained,
    ) -> PipelineResult<Option<MutexGuard<'a, Vec<SharpenTargets>>>> {
        let FinishStage {
            edits,
            opts,
            target: p,
            display,
            dcp,
            masks,
        } = stage;
        let (out_w, out_h) = display.dims;
        let sharpen_active = edits.detail.sharpen_active();
        let sharpen = final_pass_active(edits, opts, masks.has_masks, dcp.is_some())
            .then(|| pools::acquire_target(&self.sharpen_pool, &self.ctx, out_w, out_h))
            .transpose()?;
        let Some(s) = sharpen.as_ref().map(|guard| &guard[0]) else {
            return Ok(sharpen);
        };
        let run_sharpen = sharpen_active || edits.masked_sharpen_active() || sharpen_preview(opts);
        if run_sharpen {
            let uniforms = self.encode_sharpen(encoder, &stage, s);
            retained.uniforms.extend(uniforms);
        }
        let effects_src = if run_sharpen {
            &s.sharpened_lin
        } else {
            &p.linear_texture
        };
        let [uniform, curves] =
            self.encode_effects_tone(encoder, edits, opts, effects_src, s, display);
        scratch.extend(self.encode_dcp_finish(
            encoder,
            dcp,
            &s.post_lin,
            display,
            finish_warn_flags(edits, opts),
            &curves,
        ));
        retained.uniforms.extend([uniform, curves]);
        Ok(sharpen)
    }
}

pub(in crate::gpu::renderer) fn final_pass_active(
    edits: &Edits,
    opts: &RenderOptions,
    has_masks: bool,
    has_dcp: bool,
) -> bool {
    edits.detail.sharpen_active()
        || sharpen_preview(opts)
        || edits.effects.any_active()
        || !edits.basic.curves.is_identity()
        || has_masks
        || has_dcp
        || opts.output_color_space != OutputColorSpace::SRgb
        || opts.finish_color_space() != OutputColorSpace::SRgb
        || opts.gamut_warn
        || opts.clip_warn
}

pub(in crate::gpu::renderer) fn finish_warn_flags(edits: &Edits, opts: &RenderOptions) -> u32 {
    let finish = opts.finish_color_space();
    let store = match active_lut(edits, opts) {
        Some(_) => finish,
        None => opts.output_color_space,
    };
    opts.gamut_warn as u32
        | ((opts.clip_warn as u32) << 1)
        | (finish.index() << 2)
        | (store.index() << 4)
}

fn sharpen_preview(opts: &RenderOptions) -> bool {
    matches!(
        opts.preview_mode,
        PreviewMode::SharpenMask | PreviewMode::SharpenRadius | PreviewMode::SharpenDetail
    )
}
