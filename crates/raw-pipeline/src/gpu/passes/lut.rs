use std::sync::Arc;

use wgpu::{BindGroupLayout, ComputePipeline, TextureViewDimension};

use crate::gpu::context::GpuContext;
use crate::gpu::display_depth::{DISPLAY_LOAD_INJECT, DISPLAY_STORE_INJECT, DisplayDepth};

use super::common::{
    display_src_entry, make_layout, make_pipeline, storage_entry, tex_entry_with, uniform_entry,
};

pub const LUT_UNIFORM_SIZE: u64 = size_of::<LutParams>() as u64;
pub const SHAPER_ROW: u32 = 4096;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LutParams {
    pub size: [u32; 2],
    pub cube_size: u32,
    pub shaper_size: u32,
    pub cube_min: [f32; 3],
    pub shaper_width: u32,
    pub cube_max: [f32; 3],
    pub amount: f32,
    pub shaper_min: [f32; 3],
    pub space: u32,
    pub shaper_max: [f32; 3],
    pub store_space: u32,
}

pub fn lut_wgsl(depth: DisplayDepth) -> String {
    include_str!("../../../assets/shaders/lut.wgsl")
        .replace(DISPLAY_LOAD_INJECT, &depth.load_wgsl(1))
        .replace(DISPLAY_STORE_INJECT, &depth.store_wgsl(3))
        .replace("// TONE_WGSL_INJECT", crate::tone::wgsl::tone_wgsl())
}

pub struct LutPass {
    pub layout: BindGroupLayout,
    pub pipeline: ComputePipeline,
}

impl LutPass {
    pub fn new(ctx: &Arc<GpuContext>, depth: DisplayDepth) -> Self {
        let layout = make_layout(
            ctx,
            "lut-bgl",
            &[
                uniform_entry(0, LUT_UNIFORM_SIZE),
                display_src_entry(1, depth),
                tex_entry_with(2, false, TextureViewDimension::D3),
                storage_entry(3, depth.format()),
                tex_entry_with(4, false, TextureViewDimension::D2),
            ],
        );
        let pipeline = make_pipeline(ctx, &layout, "lut.wgsl", &lut_wgsl(depth));

        Self { layout, pipeline }
    }
}
