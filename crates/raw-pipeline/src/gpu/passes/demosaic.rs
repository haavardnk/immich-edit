// color-space: Bayer or X-Trans f32 mosaic in → linear scene-referred Rgba16Float out
use std::sync::Arc;

use wgpu::{BindGroupLayout, ComputePipeline, TextureFormat};

use crate::cpu::demosaic::{MARKESTEIJN_BORDER, MARKESTEIJN_SLOTS, RCD_BORDER};
use crate::gpu::context::GpuContext;

use super::common::{
    make_layout, make_pipeline, storage_buffer_entry, storage_buffer_entry_rw, storage_entry,
    uniform_entry_unsized,
};

pub const SUPERPIXEL_WGSL: &str = include_str!("../../../assets/shaders/superpixel.wgsl");
const RCD_COMMON_WGSL: &str = include_str!("../../../assets/shaders/rcd_common.wgsl");
pub const RCD_PAD_WGSL: &str = include_str!("../../../assets/shaders/rcd_pad.wgsl");
const RCD_DIRECTIONS_WGSL: &str = include_str!("../../../assets/shaders/rcd_directions.wgsl");
const RCD_GREEN_WGSL: &str = include_str!("../../../assets/shaders/rcd_green.wgsl");
const RCD_CHROMA_WGSL: &str = include_str!("../../../assets/shaders/rcd_chroma.wgsl");
const RCD_OUTPUT_WGSL: &str = include_str!("../../../assets/shaders/rcd_output.wgsl");

const MARKESTEIJN_COMMON_WGSL: &str =
    include_str!("../../../assets/shaders/markesteijn_common.wgsl");
pub const MARKESTEIJN_PAD_WGSL: &str = include_str!("../../../assets/shaders/markesteijn_pad.wgsl");
const MARKESTEIJN_GREEN_WGSL: &str = include_str!("../../../assets/shaders/markesteijn_green.wgsl");
const MARKESTEIJN_CHROMA_WGSL: &str =
    include_str!("../../../assets/shaders/markesteijn_chroma.wgsl");
const MARKESTEIJN_DERIVATIVE_WGSL: &str =
    include_str!("../../../assets/shaders/markesteijn_derivative.wgsl");
const MARKESTEIJN_HOMOGENEITY_WGSL: &str =
    include_str!("../../../assets/shaders/markesteijn_homogeneity.wgsl");
const MARKESTEIJN_OUTPUT_WGSL: &str =
    include_str!("../../../assets/shaders/markesteijn_output.wgsl");

pub(crate) const RCD_STAGES: [(&str, &str); 5] = [
    ("rcd_pad.wgsl", RCD_PAD_WGSL),
    ("rcd_directions.wgsl", RCD_DIRECTIONS_WGSL),
    ("rcd_green.wgsl", RCD_GREEN_WGSL),
    ("rcd_chroma.wgsl", RCD_CHROMA_WGSL),
    ("rcd_output.wgsl", RCD_OUTPUT_WGSL),
];

pub(crate) const MARKESTEIJN_STAGES: [(&str, &str); 6] = [
    ("markesteijn_pad.wgsl", MARKESTEIJN_PAD_WGSL),
    ("markesteijn_green.wgsl", MARKESTEIJN_GREEN_WGSL),
    ("markesteijn_chroma.wgsl", MARKESTEIJN_CHROMA_WGSL),
    ("markesteijn_derivative.wgsl", MARKESTEIJN_DERIVATIVE_WGSL),
    ("markesteijn_homogeneity.wgsl", MARKESTEIJN_HOMOGENEITY_WGSL),
    ("markesteijn_output.wgsl", MARKESTEIJN_OUTPUT_WGSL),
];

pub fn rcd_wgsl(pass: &str) -> String {
    format!("const PAD: i32 = {RCD_BORDER};\n{RCD_COMMON_WGSL}\n{pass}")
}

pub fn markesteijn_wgsl(pass: &str) -> String {
    format!(
        "const PAD: i32 = {MARKESTEIJN_BORDER};\nconst SLOTS: u32 = {MARKESTEIJN_SLOTS};\n{MARKESTEIJN_COMMON_WGSL}\n{pass}"
    )
}

pub struct DemosaicPass {
    pub layout: BindGroupLayout,
    pub superpixel: ComputePipeline,
    pub rcd: RcdPass,
    pub markesteijn: MarkesteijnPass,
}

pub struct MarkesteijnPass {
    pub layout: BindGroupLayout,
    pub stages: [ComputePipeline; 6],
}

pub struct RcdPass {
    pub layout: BindGroupLayout,
    pub stages: [ComputePipeline; 5],
}

impl DemosaicPass {
    pub fn new(ctx: &Arc<GpuContext>) -> Self {
        let layout = make_layout(
            ctx,
            "demosaic-bgl",
            &[
                uniform_entry_unsized(0),
                storage_buffer_entry(1),
                storage_entry(2, ctx.linear_format),
            ],
        );
        let superpixel = make_pipeline(ctx, &layout, "superpixel.wgsl", SUPERPIXEL_WGSL);
        Self {
            layout,
            superpixel,
            rcd: RcdPass::new(ctx),
            markesteijn: MarkesteijnPass::new(ctx),
        }
    }
}

impl MarkesteijnPass {
    fn new(ctx: &Arc<GpuContext>) -> Self {
        let layout = make_layout(
            ctx,
            "markesteijn-bgl",
            &[
                uniform_entry_unsized(0),
                storage_buffer_entry(1),
                storage_buffer_entry(2),
                storage_buffer_entry_rw(3),
                storage_buffer_entry_rw(4),
                storage_buffer_entry_rw(5),
                storage_buffer_entry_rw(6),
                storage_buffer_entry_rw(7),
                storage_buffer_entry_rw(8),
                storage_entry(9, ctx.linear_format),
            ],
        );
        let stages = MARKESTEIJN_STAGES
            .map(|(label, pass)| make_pipeline(ctx, &layout, label, &markesteijn_wgsl(pass)));
        Self { layout, stages }
    }
}

impl RcdPass {
    fn new(ctx: &Arc<GpuContext>) -> Self {
        let layout = make_layout(
            ctx,
            "rcd-bgl",
            &[
                uniform_entry_unsized(0),
                storage_buffer_entry(1),
                storage_buffer_entry_rw(2),
                storage_buffer_entry_rw(3),
                storage_buffer_entry_rw(4),
                storage_buffer_entry_rw(5),
                storage_buffer_entry_rw(6),
                storage_entry(7, ctx.linear_format),
            ],
        );
        let stages =
            RCD_STAGES.map(|(label, pass)| make_pipeline(ctx, &layout, label, &rcd_wgsl(pass)));
        Self { layout, stages }
    }
}

pub(super) fn linear_format_str(fmt: TextureFormat) -> &'static str {
    match fmt {
        TextureFormat::Rgba16Float => "rgba16float",
        TextureFormat::Rgba32Float => "rgba32float",
        _ => "rgba16float",
    }
}
