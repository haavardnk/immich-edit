pub mod ai_denoise;
pub mod blur;
pub mod box_filter;
pub mod brightness;
pub mod bw;
pub mod capture_sharpen;
pub mod clarity;
pub mod color_grade;
pub mod color_matrix;
pub mod color_nr;
pub mod contrast;
pub mod curves;
pub mod dcp_profile;
pub mod dehaze;
pub(crate) mod denoise;
pub mod exposure;
pub mod file_exposure;
pub mod grain;
pub mod hdr;
pub mod hsl;
pub mod lens_blur;
pub mod lens_ca;
pub mod lens_correction;
pub mod lens_distortion;
pub mod lens_profile;
pub mod lens_vignette;
pub mod luma_nr;
pub mod lut;
pub mod masks;
pub mod presence;
pub mod retouch;
pub mod sample;
pub mod saturation;
pub mod sharpen;
pub mod texture;
pub mod tone_regions;
pub mod transform;
pub mod user_wb;
pub mod vibrance;
pub mod vignette;
pub mod wgsl;
pub mod white_balance;

#[cfg(test)]
mod shader_parity;
#[cfg(test)]
mod tests;

use crate::PipelineResult;
use crate::cpu::fused::{CpuFusedOp, FusedSegment, apply_segment};
use crate::edits::Edits;

pub struct LinearImage {
    pub rgb: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

impl LinearImage {
    pub fn new(rgb: Vec<f32>, width: usize, height: usize) -> Self {
        Self { rgb, width, height }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Sensor,
    WhiteBalance,
    Tone,
    Color,
    Geometry,
    Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuPass {
    Denoise,
    Lens,
    Retouch,
    Dehaze,
    LensBlur,
    Effects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuRoute {
    Fused,
    Presence,
    Detail,
    Pass(GpuPass),
    Manifest,
}

#[derive(Clone)]
pub struct RenderContext {
    pub wb_coeffs: [f32; 4],
    pub cam_to_srgb: [[f32; 3]; 3],
    pub file_gain: f32,
    pub is_raw: bool,
    pub capture_sigma: Option<capture_sharpen::CaptureSigma>,
    pub preview_mode: crate::frame::PreviewMode,
    pub roi: Option<crate::edits::CropRect>,
    pub dcp: Option<std::sync::Arc<ResolvedDcp>>,
    pub output_scale: f32,
    pub white: crate::color::SceneWhite,
}

#[derive(Clone)]
pub struct ResolvedDcp {
    pub base_table: Option<std::sync::Arc<crate::dcp::HueSatMap>>,
    pub look_table: Option<std::sync::Arc<crate::dcp::HueSatMap>>,
    pub tone_curve: Option<std::sync::Arc<crate::dcp::ToneCurve>>,
    pub to_pp: [[f32; 3]; 3],
    pub from_pp: [[f32; 3]; 3],
    pub baseline_gain: f32,
}

impl ResolvedDcp {
    pub fn default_color() -> Self {
        static CURVE: std::sync::OnceLock<std::sync::Arc<crate::dcp::ToneCurve>> =
            std::sync::OnceLock::new();
        let tone_curve = CURVE
            .get_or_init(|| {
                std::sync::Arc::new(crate::dcp::ToneCurve::new(
                    crate::color::DEFAULT_COLOR_TONE_CURVE.to_vec(),
                ))
            })
            .clone();
        Self {
            base_table: None,
            look_table: None,
            tone_curve: Some(tone_curve),
            to_pp: crate::color::srgb_lin_to_prophoto_matrix(),
            from_pp: crate::color::prophoto_to_srgb_lin_matrix(),
            baseline_gain: 1.0,
        }
    }

    pub fn with_gain(self, gain: f32) -> Self {
        Self {
            baseline_gain: self.baseline_gain * gain,
            ..self
        }
    }
}

pub fn resolve_dcp(
    profile: &crate::dcp::DcpProfile,
    edits: &crate::edits::DcpEdits,
    weight: f32,
) -> ResolvedDcp {
    let base_table = if edits.use_base_table {
        match (&profile.huesatmap1, &profile.huesatmap2) {
            (Some(a), Some(b)) => Some(std::sync::Arc::new(crate::color::merge_huesat(
                a.as_ref(),
                b.as_ref(),
                weight,
            ))),
            (Some(a), None) => Some(a.clone()),
            (None, Some(b)) => Some(b.clone()),
            (None, None) => None,
        }
    } else {
        None
    };
    let look_table = if edits.use_look_table {
        profile.look_table.clone()
    } else {
        None
    };
    let tone_curve = if edits.use_tone_curve {
        if profile.has_tone_curve() {
            profile.tone_curve.clone()
        } else if profile.is_adobe() {
            static FALLBACK: std::sync::OnceLock<std::sync::Arc<crate::dcp::ToneCurve>> =
                std::sync::OnceLock::new();
            Some(
                FALLBACK
                    .get_or_init(|| {
                        std::sync::Arc::new(crate::dcp::ToneCurve::new(
                            crate::color::DCP_FALLBACK_TONE_CURVE.to_vec(),
                        ))
                    })
                    .clone(),
            )
        } else {
            None
        }
    } else {
        None
    };
    ResolvedDcp {
        base_table,
        look_table,
        tone_curve,
        to_pp: crate::color::srgb_lin_to_prophoto_matrix(),
        from_pp: crate::color::prophoto_to_srgb_lin_matrix(),
        baseline_gain: if edits.use_baseline_exposure {
            2f32.powf(profile.baseline_exposure_offset)
        } else {
            1.0
        },
    }
}

#[derive(Clone)]
pub struct SharpenDeltaMap {
    pub values: std::sync::Arc<Vec<f32>>,
    pub width: usize,
    pub height: usize,
}

impl SharpenDeltaMap {
    pub fn sample(&self, x: usize, y: usize, w: usize, h: usize) -> f32 {
        let sx = (x * self.width / w.max(1)).min(self.width.saturating_sub(1));
        let sy = (y * self.height / h.max(1)).min(self.height.saturating_sub(1));
        self.values[sy * self.width + sx]
    }
}

#[derive(Clone, Default)]
pub struct OpScratch {
    pub shadows: Option<std::sync::Arc<tone_regions::ShadowsGuide>>,
    pub sharpen_delta: Option<SharpenDeltaMap>,
}

#[derive(Clone)]
pub struct OpContext {
    pub render: RenderContext,
    pub scratch: OpScratch,
}

pub struct GpuOp {
    pub field_name: &'static str,
    pub functions: &'static str,
    pub apply: &'static str,
    pub vec4_count: usize,
}

impl GpuOp {
    pub const fn new(
        field_name: &'static str,
        functions: &'static str,
        apply: &'static str,
    ) -> Self {
        Self {
            field_name,
            functions,
            apply,
            vec4_count: 1,
        }
    }
}

pub trait Op: Send + Sync {
    fn id(&self) -> &'static str;
    fn stage(&self) -> Stage;
    fn order(&self) -> i32 {
        0
    }
    fn is_active(&self, edits: &Edits) -> bool;
    fn applies(&self, _ctx: &RenderContext) -> bool {
        true
    }
    fn to_doc(&self, _edits: &Edits) -> Option<serde_json::Value> {
        None
    }
    fn apply_doc(&self, _value: &serde_json::Value, _edits: &mut Edits) {}
    fn cpu_fused(&self, _edits: &Edits, _ctx: &OpContext) -> Option<CpuFusedOp> {
        None
    }
    fn apply_cpu(
        &self,
        image: &mut LinearImage,
        ctx: &OpContext,
        edits: &Edits,
    ) -> PipelineResult<()> {
        if let Some(op) = self.cpu_fused(edits, ctx) {
            let mut seg = FusedSegment::default();
            seg.push(op);
            apply_segment(image, &seg);
        }
        Ok(())
    }
    fn gpu(&self) -> Option<GpuOp> {
        None
    }
    fn gpu_route(&self) -> GpuRoute;
    fn write_gpu_uniform(&self, _edits: &Edits, _ctx: &OpContext, _dst: &mut [f32]) {}
}

pub struct OpRegistry {
    ops: Vec<Box<dyn Op>>,
}

impl OpRegistry {
    pub fn new(mut ops: Vec<Box<dyn Op>>) -> Self {
        ops.sort_by_key(|o| (o.stage(), o.order()));
        Self { ops }
    }

    pub fn ops(&self) -> &[Box<dyn Op>] {
        &self.ops
    }

    pub fn active<'a>(&'a self, edits: &'a Edits) -> impl Iterator<Item = &'a Box<dyn Op>> + 'a {
        self.ops.iter().filter(move |o| o.is_active(edits))
    }
}

pub fn default_registry() -> OpRegistry {
    OpRegistry::new(vec![
        Box::new(ai_denoise::AiDenoiseOp),
        Box::new(lens_profile::LensProfileOp),
        Box::new(lens_distortion::LensDistortionOp),
        Box::new(lens_vignette::LensVignetteOp),
        Box::new(lens_ca::LensCaOp),
        Box::new(white_balance::WhiteBalanceOp),
        Box::new(color_matrix::ColorMatrixOp),
        Box::new(user_wb::UserWbOp),
        Box::new(retouch::RetouchOp),
        Box::new(color_nr::ColorNrOp),
        Box::new(luma_nr::LumaNrOp),
        Box::new(capture_sharpen::CaptureSharpenOp),
        Box::new(texture::TextureOp),
        Box::new(clarity::ClarityOp),
        Box::new(dehaze::DehazeOp),
        Box::new(lens_blur::LensBlurOp),
        Box::new(exposure::ExposureOp),
        Box::new(brightness::BrightnessOp),
        Box::new(tone_regions::ToneRegionsOp),
        Box::new(contrast::ContrastOp),
        Box::new(curves::CurvesOp),
        Box::new(saturation::SaturationOp),
        Box::new(vibrance::VibranceOp),
        Box::new(hsl::HslOp),
        Box::new(bw::BwOp),
        Box::new(color_grade::ColorGradeOp),
        Box::new(dcp_profile::DcpProfileOp),
        Box::new(file_exposure::FileExposureOp),
        Box::new(lut::Lut3dOp),
        Box::new(transform::TransformOp),
        Box::new(sharpen::SharpenOp),
        Box::new(vignette::VignetteOp),
        Box::new(grain::GrainOp),
        Box::new(hdr::HdrOp),
        Box::new(masks::MasksOp),
    ])
}
