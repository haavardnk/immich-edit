use rayon::prelude::*;

use crate::math::srgb_to_linear;

#[inline(always)]
fn dither_tpdf(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x8da6_b343);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    let low = (h & 0xffff) as f32 / 65535.0;
    let high = (h >> 16) as f32 / 65535.0;
    low - high
}

pub(super) fn linear_from_rgb8(rgb: &[u8]) -> Vec<f32> {
    rgb.par_iter()
        .enumerate()
        .map(|(i, &v)| srgb_to_linear(((v as f32 + dither_tpdf(i as u32)) / 255.0).clamp(0.0, 1.0)))
        .collect()
}

pub(super) fn linear_from_rgb16(rgb: &[u16]) -> Vec<f32> {
    rgb.iter()
        .map(|&v| srgb_to_linear(v as f32 / 65535.0))
        .collect()
}

pub(super) fn rgba8_to_rgb8(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for chunk in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&chunk[..3]);
    }
    rgb
}

pub(super) fn rgba16_to_rgb16(rgba: &[u16]) -> Vec<u16> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for chunk in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&chunk[..3]);
    }
    rgb
}

pub(super) fn gray8_to_rgb8(g: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(g.len() * 3);
    for &v in g {
        rgb.extend_from_slice(&[v, v, v]);
    }
    rgb
}

pub(super) fn be_bytes_to_u16(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect()
}
