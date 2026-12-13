use std::iter::once;

use crate::encode::{EncodeInput, RGB8, RGB16, RGBA8, encode_bytes, hdr_encode_bytes, pixel_bytes};
use crate::finish::has_final_stage;
use crate::finish::working_set::finish_bytes;
use crate::frame::{RawFrame, RenderOptions};
use crate::gpu::display_depth::DisplayDepth;
use crate::gpu::renderer::display_tiles::ContextPlan;
use crate::hdr::GAIN_TEXEL_BYTES;
use crate::tile::Rect;

const F32: u64 = 4;
const RGBA_F16: u64 = 8;
const DENOISE_PLANE: u64 = 14;
const SOURCE: u64 = 6;
const CONTEXT: u64 = 48;

pub(super) fn upload(frame: &RawFrame, window: Rect, rgba: bool) -> u64 {
    let whole = Rect::full((frame.meta.width as u32, frame.meta.height as u32));
    let copy = if window == whole {
        0
    } else {
        pixel_bytes(window.dims(), F32 * frame.cpp as u64)
    };
    let rgba = if rgba && frame.cpp == 3 {
        pixel_bytes(window.dims(), RGBA_F16)
    } else {
        0
    };
    copy + rgba
}

pub(super) fn denoise_plane(input: (u32, u32)) -> u64 {
    pixel_bytes(input, DENOISE_PLANE)
}

pub(super) fn held(out: (u32, u32), depth: DisplayDepth, gain: bool) -> u64 {
    let texel = match depth {
        DisplayDepth::Sixteen => RGB16,
        DisplayDepth::Eight => RGBA8,
    };
    let gain = if gain { GAIN_TEXEL_BYTES } else { 0 };
    pixel_bytes(out, texel + gain)
}

pub(super) fn display(
    out: (u32, u32),
    depth: DisplayDepth,
    options: &RenderOptions,
    gain: bool,
) -> u64 {
    let sixteen = depth == DisplayDepth::Sixteen;
    let finished = match (has_final_stage(out.0, out.1, options), sixteen) {
        (true, true) => finish_bytes(true, out, options, gain),
        (true, false) => pixel_bytes(out, RGB8) + finish_bytes(false, out, options, gain),
        (false, true) => encoded(EncodeInput::Rgb16, out, options, gain),
        (false, false) => encoded(EncodeInput::Rgba8, out, options, gain),
    };
    held(out, depth, gain) + finished
}

fn encoded(input: EncodeInput, out: (u32, u32), options: &RenderOptions, gain: bool) -> u64 {
    encode_bytes(input, &options.output, out).max(hdr_encode_bytes(gain, &options.output, out))
}

pub(super) fn source(dims: (u32, u32)) -> u64 {
    pixel_bytes(dims, SOURCE)
}

pub(super) fn context(plan: &ContextPlan) -> u64 {
    let levels = plan
        .coarse()
        .map(|coarse| plan.level_dims(plan.level(coarse)));
    once(plan.lo())
        .chain(levels)
        .map(|dims| pixel_bytes(dims, CONTEXT))
        .sum()
}
