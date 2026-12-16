use std::sync::OnceLock;

use half::f16;
use rayon::prelude::*;

use super::params::GainMapParams;
use crate::hdr::SourceGain;
use crate::math::srgb_to_linear;

const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];
const DARK: f32 = 1.0 / 1024.0;
const LOG2_LIMIT: f32 = 8.0;

pub(in crate::decode) struct GainImage {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub recovery: Vec<f32>,
}

pub(in crate::decode) struct SdrBase<'a> {
    pub width: usize,
    pub height: usize,
    pub rgb8: &'a [u8],
}

impl GainImage {
    pub fn from_u8(width: usize, height: usize, channels: usize, values: &[u8]) -> Option<Self> {
        (values.len() == width * height * channels && width > 0 && height > 0).then(|| Self {
            width,
            height,
            channels,
            recovery: values.iter().map(|v| f32::from(*v) / 255.0).collect(),
        })
    }

    fn at(&self, x: usize, y: usize) -> [f32; 3] {
        let i = (y * self.width + x) * self.channels;
        match self.channels {
            1 => [self.recovery[i]; 3],
            _ => [self.recovery[i], self.recovery[i + 1], self.recovery[i + 2]],
        }
    }
}

fn linear_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|v| srgb_to_linear(v as f32 / 255.0)))
}

impl SdrBase<'_> {
    fn region_mean(&self, gx: usize, gy: usize, gw: usize, gh: usize) -> [f32; 3] {
        let lut = linear_lut();
        let x0 = gx * self.width / gw;
        let x1 = ((gx + 1) * self.width / gw).max(x0 + 1).min(self.width);
        let y0 = gy * self.height / gh;
        let y1 = ((gy + 1) * self.height / gh).max(y0 + 1).min(self.height);
        let mut sum = [0.0f32; 3];
        for y in y0..y1 {
            let row = &self.rgb8[(y * self.width + x0) * 3..(y * self.width + x1) * 3];
            for px in row.as_chunks::<3>().0 {
                sum[0] += lut[usize::from(px[0])];
                sum[1] += lut[usize::from(px[1])];
                sum[2] += lut[usize::from(px[2])];
            }
        }
        let n = ((x1 - x0) * (y1 - y0)) as f32;
        sum.map(|s| s / n)
    }
}

fn luma(rgb: [f32; 3]) -> f32 {
    rgb[0] * LUMA[0] + rgb[1] * LUMA[1] + rgb[2] * LUMA[2]
}

fn log2_gain(params: &GainMapParams, recovery: [f32; 3], sdr: [f32; 3]) -> f32 {
    let gains: [f32; 3] = std::array::from_fn(|i| {
        let lr = recovery[i].clamp(0.0, 1.0).powf(1.0 / params.gamma[i]);
        params.min[i] + (params.max[i] - params.min[i]) * lr
    });
    let sdr_luma = luma(sdr);
    if sdr_luma < DARK {
        return luma(gains);
    }
    let hdr: [f32; 3] = std::array::from_fn(|i| {
        (sdr[i] + params.offset_sdr[i]) * gains[i].exp2() - params.offset_hdr[i]
    });
    (luma(hdr).max(DARK) / sdr_luma)
        .log2()
        .clamp(-LOG2_LIMIT, LOG2_LIMIT)
}

pub(in crate::decode) fn source_gain(
    params: &GainMapParams,
    gain: &GainImage,
    base: &SdrBase,
) -> SourceGain {
    let (gw, gh) = (gain.width, gain.height);
    let mut log2 = vec![f16::ZERO; gw * gh];
    log2.par_chunks_mut(gw).enumerate().for_each(|(gy, row)| {
        for (gx, out) in row.iter_mut().enumerate() {
            let sdr = base.region_mean(gx, gy, gw, gh);
            *out = f16::from_f32(log2_gain(params, gain.at(gx, gy), sdr));
        }
    });
    SourceGain {
        width: gw as u32,
        height: gh as u32,
        log2,
    }
}

#[cfg(test)]
mod tests;
