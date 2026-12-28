use super::{GpuOp, Op, OpContext, RenderContext, Stage};
use crate::cpu::fused::CpuFusedOp;
use crate::edits::Edits;
use crate::math::smoothstep;

pub struct FileExposureOp;

const ROLLOFF_START: f32 = 0.25;
const ROLLOFF_END: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct HighlightRestore {
    gain: f32,
    to_source: f32,
}

impl HighlightRestore {
    fn new(ctx: &RenderContext) -> Self {
        let baseline_gain = ctx.dcp.as_ref().map_or(ctx.file_gain, |d| d.baseline_gain);
        Self {
            gain: (1.0 / ctx.file_gain).max(1.0),
            to_source: 1.0 / baseline_gain,
        }
    }

    #[inline(always)]
    pub(crate) fn apply(self, rgb: [f32; 3]) -> [f32; 3] {
        let source_peak = rgb[0].max(rgb[1]).max(rgb[2]) * self.to_source;
        let share = smoothstep(ROLLOFF_START, ROLLOFF_END, source_peak);
        let gain = 1.0 + (self.gain - 1.0) * share;
        rgb.map(|v| v * gain)
    }
}

impl Op for FileExposureOp {
    fn id(&self) -> &'static str {
        "file_exposure"
    }
    fn gpu_route(&self) -> super::GpuRoute {
        super::GpuRoute::Fused
    }
    fn stage(&self) -> Stage {
        Stage::Tone
    }
    fn order(&self) -> i32 {
        -4
    }
    fn is_active(&self, _edits: &Edits) -> bool {
        true
    }
    fn applies(&self, ctx: &RenderContext) -> bool {
        ctx.file_gain < 1.0
    }
    fn cpu_fused(&self, _edits: &Edits, ctx: &OpContext) -> Option<CpuFusedOp> {
        Some(CpuFusedOp::HighlightRestore(HighlightRestore::new(
            &ctx.render,
        )))
    }
    fn gpu(&self) -> Option<GpuOp> {
        Some(GpuOp::new(
            "file_exposure",
            include_str!("../../assets/shaders/ops/file_exposure.wgsl"),
            "lin = file_exposure_apply(lin, p.file_exposure);",
        ))
    }
    fn write_gpu_uniform(&self, _edits: &Edits, ctx: &OpContext, dst: &mut [f32]) {
        let restore = HighlightRestore::new(&ctx.render);
        dst[..4].copy_from_slice(&[restore.gain, restore.to_source, ROLLOFF_START, ROLLOFF_END]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(rgb: [f32; 3], file_gain: f32, profile_gain: f32) -> [f32; 3] {
        let baseline_gain = file_gain * profile_gain;
        let restore = HighlightRestore {
            gain: 1.0 / file_gain,
            to_source: 1.0 / baseline_gain,
        };
        restore.apply(rgb.map(|v| v * baseline_gain))
    }

    #[test]
    fn a_darker_baseline_holds_midtones_and_keeps_white() {
        for profile_gain in [1.0, 0.8, 1.3] {
            for source in [0.0, 0.05, 0.18, 0.25] {
                let out = rendered([source; 3], 0.6, profile_gain)[0];
                assert!((out - source * 0.6 * profile_gain).abs() < 1e-6);
            }
            for source in [1.0, 1.5, 3.0] {
                let out = rendered([source; 3], 0.6, profile_gain)[0];
                assert!((out - source * profile_gain).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn the_rolloff_never_reverses_tones() {
        let tones: Vec<f32> = (0..400)
            .map(|i| rendered([i as f32 / 200.0; 3], 1.0 / 32.0, 1.0)[0])
            .collect();
        assert!(tones.is_sorted());
    }

    #[test]
    fn the_rolloff_keeps_channel_ratios() {
        let [r, g, b] = rendered([0.8, 0.4, 0.2], 0.6, 1.0);
        assert!((r / g - 2.0).abs() < 1e-5 && (g / b - 2.0).abs() < 1e-5);
    }
}
