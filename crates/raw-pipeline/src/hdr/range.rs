use rayon::prelude::*;

use super::{GainPlane, HdrHistogram};
use crate::color::Transfer;
use crate::finish::Pixels;

pub const RANGE_BANDS: [[u8; 3]; 4] = [
    [240, 190, 70],
    [236, 120, 50],
    [214, 66, 120],
    [140, 80, 220],
];
pub const RANGE_LIMIT: [u8; 3] = [70, 210, 230];
pub const LIMIT_MARGIN_STOPS: f32 = 0.1;
pub const HDR_HISTOGRAM_BINS: usize = 64;
const SDR_DIM: f32 = 0.75;

struct Display<'a> {
    pixels: Pixels<'a>,
    linear8: [f32; 256],
    transfer: Transfer,
}

impl<'a> Display<'a> {
    fn new(pixels: Pixels<'a>, transfer: Transfer) -> Self {
        Self {
            pixels,
            linear8: std::array::from_fn(|v| transfer.to_linear(v as f32 / 255.0)),
            transfer,
        }
    }

    fn len(&self) -> usize {
        match self.pixels {
            Pixels::Rgb8(rgb) => rgb.len() / 3,
            Pixels::Rgba8(rgba) => rgba.len() / 4,
            Pixels::Rgb16(rgb) => rgb.len() / 3,
        }
    }

    fn rgb8(&self, i: usize) -> [u8; 3] {
        match self.pixels {
            Pixels::Rgb8(rgb) => [rgb[3 * i], rgb[3 * i + 1], rgb[3 * i + 2]],
            Pixels::Rgba8(rgba) => [rgba[4 * i], rgba[4 * i + 1], rgba[4 * i + 2]],
            Pixels::Rgb16(rgb) => [0, 1, 2].map(|c| (rgb[3 * i + c] >> 8) as u8),
        }
    }

    fn peak_linear(&self, i: usize) -> f32 {
        match self.pixels {
            Pixels::Rgb16(rgb) => {
                let peak = rgb[3 * i].max(rgb[3 * i + 1]).max(rgb[3 * i + 2]);
                self.transfer.to_linear(f32::from(peak) / 65535.0)
            }
            _ => {
                let [r, g, b] = self.rgb8(i);
                self.linear8[usize::from(r.max(g).max(b))]
            }
        }
    }

    fn stops(&self, i: usize, plane: &GainPlane) -> f32 {
        self.peak_linear(i).max(f32::MIN_POSITIVE).log2() + plane.log2[i].to_f32()
    }
}

fn band(stops: f32, headroom_stops: f32) -> Option<[u8; 3]> {
    if stops <= 0.0 {
        return None;
    }
    if stops >= headroom_stops - LIMIT_MARGIN_STOPS {
        return Some(RANGE_LIMIT);
    }
    Some(RANGE_BANDS[(stops as usize).min(RANGE_BANDS.len() - 1)])
}

fn grey([r, g, b]: [u8; 3]) -> [u8; 3] {
    let luma = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
    [(luma * SDR_DIM).round() as u8; 3]
}

pub fn paint(pixels: Pixels<'_>, transfer: Transfer, plane: &GainPlane) -> Vec<u8> {
    let display = Display::new(pixels, transfer);
    let mut out = vec![0u8; display.len() * 3];
    out.par_chunks_mut(3).enumerate().for_each(|(i, dst)| {
        let paint = band(display.stops(i, plane), plane.headroom_stops)
            .unwrap_or_else(|| grey(display.rgb8(i)));
        dst.copy_from_slice(&paint);
    });
    out
}

pub fn hdr_histogram(pixels: Pixels<'_>, transfer: Transfer, plane: &GainPlane) -> HdrHistogram {
    let display = Display::new(pixels, transfer);
    let mut bins = vec![0u32; HDR_HISTOGRAM_BINS];
    let scale = HDR_HISTOGRAM_BINS as f32 / plane.headroom_stops;
    for i in 0..display.len() {
        let stops = display.stops(i, plane);
        if stops > 0.0 {
            bins[((stops * scale) as usize).min(HDR_HISTOGRAM_BINS - 1)] += 1;
        }
    }
    HdrHistogram {
        bins,
        headroom_stops: plane.headroom_stops,
    }
}

#[cfg(test)]
mod tests {
    use half::f16;

    use super::*;

    fn plane(gains: &[f32], headroom_stops: f32) -> GainPlane {
        GainPlane {
            width: gains.len() as u32,
            height: 1,
            log2: gains.iter().map(|g| f16::from_f32(*g)).collect(),
            headroom_stops,
        }
    }

    fn painted(rgb: &[u8], gains: &[f32], headroom_stops: f32) -> Vec<[u8; 3]> {
        let out = paint(
            Pixels::Rgb8(rgb),
            Transfer::Srgb,
            &plane(gains, headroom_stops),
        );
        out.as_chunks::<3>().0.to_vec()
    }

    #[test]
    fn each_stop_above_white_takes_its_band_and_the_limit_its_own() {
        let white = [255u8; 15];
        let got = painted(&white, &[0.5, 1.5, 2.5, 3.5, 3.95], 4.0);
        let want = [
            RANGE_BANDS[0],
            RANGE_BANDS[1],
            RANGE_BANDS[2],
            RANGE_BANDS[3],
            RANGE_LIMIT,
        ];
        if got != want {
            panic!("bands {got:?}, want {want:?}");
        }
    }

    #[test]
    fn pixels_within_sdr_turn_a_dimmed_grey() {
        let got = painted(&[200, 100, 50, 255, 255, 255], &[0.0, 0.0], 2.0);
        if got[0][0] != got[0][1] || got[0][1] != got[0][2] || got[0][0] >= 120 {
            panic!("an SDR pixel painted {:?}", got[0]);
        }
        if got[1] != [191; 3] {
            panic!("SDR white with no gain painted {:?}", got[1]);
        }
    }

    #[test]
    fn a_dark_pixel_lifted_past_white_counts_from_its_own_value() {
        let half = 188u8;
        let got = painted(&[half, half, half], &[1.5], 2.0);
        if got[0] != RANGE_BANDS[0] {
            panic!("half-white lifted 1.5 stops painted {:?}", got[0]);
        }
    }

    #[test]
    fn the_histogram_counts_only_pixels_above_white_by_stop() {
        let rgb = [128u8, 128, 128, 255, 255, 255, 255, 255, 255, 255, 255, 255];
        let hist = hdr_histogram(
            Pixels::Rgb8(&rgb),
            Transfer::Srgb,
            &plane(&[0.5, 0.0, 1.0, 9.0], 2.0),
        );
        let filled: Vec<(usize, u32)> = hist
            .bins
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| *n > 0)
            .collect();
        let want = vec![(HDR_HISTOGRAM_BINS / 2, 1), (HDR_HISTOGRAM_BINS - 1, 1)];
        if filled != want || hist.headroom_stops != 2.0 {
            panic!(
                "filled bins {filled:?} at {} stops, want {want:?}",
                hist.headroom_stops
            );
        }
    }

    #[test]
    fn every_pixel_layout_paints_the_same() {
        let rgb = [255u8, 240, 200, 30, 60, 90];
        let rgba = [255u8, 240, 200, 0, 30, 60, 90, 7];
        let rgb16: Vec<u16> = rgb.iter().map(|v| u16::from(*v) * 257).collect();
        let gains = plane(&[1.2, 0.0], 2.0);
        let layouts = [
            Pixels::Rgb8(&rgb),
            Pixels::Rgba8(&rgba),
            Pixels::Rgb16(&rgb16),
        ];
        let got: Vec<Vec<u8>> = layouts
            .iter()
            .map(|p| paint(*p, Transfer::Srgb, &gains))
            .collect();
        if got.iter().any(|g| *g != got[0]) {
            panic!("layouts painted {got:?}");
        }
    }
}
