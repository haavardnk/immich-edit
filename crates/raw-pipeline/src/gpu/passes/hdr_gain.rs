// color-space: linear scene-referred Rgba16Float in → log2 HDR gain R32Float out (DCP look in linear ProPhoto, before the profile tone curve)
use std::sync::Arc;

use wgpu::{BindGroupLayout, ComputePipeline, TextureFormat, TextureViewDimension};

use crate::dcp::HueSatMap;
use crate::gpu::context::GpuContext;
use crate::hdr::HdrGain;

use super::common::{make_layout, make_pipeline_raw, storage_entry, tex_entry_with, uniform_entry};
use super::dcp_huesat::{HUESAT_TABLE_WGSL, PROFILE_TONE_LUT_WGSL, profile_tone_lut};

pub const HDR_GAIN_FORMAT: TextureFormat = TextureFormat::R32Float;
const HDR_GAIN_UNIFORM_SIZE: u64 = size_of::<HdrGainParams>() as u64;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HdrGainParams {
    pub dims: [u32; 4],
    pub to_pp: [[f32; 4]; 3],
    pub flags: [u32; 4],
    pub curve: [[f32; 4]; 2],
    pub tone_lut: [[f32; 4]; 64],
}

impl HdrGainParams {
    pub(crate) fn new(gain: &HdrGain<'_>, table: &HueSatMap) -> Self {
        let row = |r: [f32; 3]| [r[0], r[1], r[2], 0.0];
        Self {
            dims: table.gpu_dims(),
            to_pp: gain.to_pp.map(row),
            flags: [gain.look.is_some() as u32, gain.tone.is_some() as u32, 0, 0],
            curve: gain.curve.uniform(),
            tone_lut: profile_tone_lut(gain.tone),
        }
    }
}

pub fn hdr_gain_wgsl() -> String {
    include_str!("../../../assets/shaders/hdr_gain.wgsl")
        .replace("// HUESAT_TABLE_INJECT", HUESAT_TABLE_WGSL)
        .replace("// PROFILE_TONE_LUT_INJECT", PROFILE_TONE_LUT_WGSL)
}

pub struct HdrGainPass {
    pub layout: BindGroupLayout,
    pub pipeline: ComputePipeline,
}

impl HdrGainPass {
    pub fn new(ctx: &Arc<GpuContext>) -> Self {
        let layout = make_layout(
            ctx,
            "hdr-gain-bgl",
            &[
                uniform_entry(0, HDR_GAIN_UNIFORM_SIZE),
                tex_entry_with(1, false, TextureViewDimension::D2),
                tex_entry_with(2, false, TextureViewDimension::D3),
                storage_entry(3, HDR_GAIN_FORMAT),
            ],
        );
        let pipeline = make_pipeline_raw(ctx, &layout, "hdr-gain-cp", &hdr_gain_wgsl());
        Self { layout, pipeline }
    }
}
