use raw_pipeline::cpu::demosaic::{bilinear, parse_xtrans, rcd, xtrans};

use crate::color::{delta_e_2000, linear_rgb_to_lab};

pub type Method = fn(&[f32], (usize, usize), &str, [f32; 3]) -> Vec<f32>;

pub const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

pub const BAYER_METHODS: [(&str, Method); 3] = [
    ("bilinear", |data, (w, h), cfa, _| bilinear(data, w, h, cfa)),
    ("rcd unbalanced", |data, (w, h), cfa, _| {
        rcd(data, w, h, cfa, [1.0; 3])
    }),
    ("rcd", |data, (w, h), cfa, gains| {
        rcd(data, w, h, cfa, gains)
    }),
];

pub const XTRANS_METHODS: [(&str, Method); 2] = [
    ("colour difference unbalanced", |data, (w, h), cfa, _| {
        xtrans(data, w, h, &xtrans_pattern(cfa))
    }),
    ("colour difference", |data, (w, h), cfa, gains| {
        balance_around(data, w, cfa, gains, |balanced| {
            xtrans(balanced, w, h, &xtrans_pattern(cfa))
        })
    }),
];

const SCORE_BORDER: usize = 8;
const ZIPPER_RISE: f64 = 2.5;

#[derive(Clone, Copy, Debug)]
pub struct Score {
    pub cpsnr: f64,
    pub delta_e: f64,
    pub zipper: f64,
}

pub fn mosaic(rgb: &[f32], w: usize, cfa: &str) -> Vec<f32> {
    Vec::from_fn(rgb.len() / 3, |i| rgb[i * 3 + channel(cfa, i % w, i / w)])
}

pub fn shifted(cfa: &str, sx: usize, sy: usize) -> String {
    let period = period(cfa);
    let bytes = cfa.as_bytes();
    (0..bytes.len())
        .map(|i| bytes[((i / period + sy) % period) * period + (i % period + sx) % period] as char)
        .collect()
}

pub fn balance_around(
    data: &[f32],
    w: usize,
    cfa: &str,
    gains: [f32; 3],
    demosaic: impl FnOnce(&[f32]) -> Vec<f32>,
) -> Vec<f32> {
    let balanced = Vec::from_fn(data.len(), |i| data[i] * gains[channel(cfa, i % w, i / w)]);
    let out = demosaic(&balanced);
    Vec::from_fn(out.len(), |i| out[i] / gains[i % 3])
}

fn xtrans_pattern(cfa: &str) -> [u8; 36] {
    parse_xtrans(cfa).unwrap_or_else(|| panic!("{cfa} is not an X-Trans pattern"))
}

fn period(cfa: &str) -> usize {
    cfa.len().isqrt()
}

fn channel(cfa: &str, x: usize, y: usize) -> usize {
    let period = period(cfa);
    match cfa.as_bytes()[(y % period) * period + x % period] {
        b'R' => 0,
        b'B' => 2,
        _ => 1,
    }
}

pub fn score(truth: &[f32], out: &[f32], w: usize, h: usize) -> Score {
    let interior: Vec<usize> = (SCORE_BORDER..h - SCORE_BORDER)
        .flat_map(|y| (SCORE_BORDER..w - SCORE_BORDER).map(move |x| y * w + x))
        .collect();
    let truth_lab = lab_plane(truth);
    let out_lab = lab_plane(out);
    let squared: f64 = interior
        .iter()
        .flat_map(|&i| (0..3).map(move |c| i * 3 + c))
        .map(|k| (srgb(truth[k]) - srgb(out[k])).powi(2))
        .sum();
    let mse = squared / (interior.len() * 3) as f64;
    let delta_e = interior
        .iter()
        .map(|&i| delta_e_2000(truth_lab[i], out_lab[i]))
        .sum::<f64>()
        / interior.len() as f64;
    let zipped = interior
        .iter()
        .filter(|&&i| zipper_at(&truth_lab, &out_lab, w, i))
        .count();
    Score {
        cpsnr: 10.0 * (1.0 / mse).log10(),
        delta_e,
        zipper: zipped as f64 / interior.len() as f64,
    }
}

fn zipper_at(truth: &[[f64; 3]], out: &[[f64; 3]], w: usize, i: usize) -> bool {
    let neighbours = [
        i - w - 1,
        i - w,
        i - w + 1,
        i - 1,
        i + 1,
        i + w - 1,
        i + w,
        i + w + 1,
    ];
    let closest = neighbours
        .into_iter()
        .min_by(|&a, &b| delta_e_76(truth[i], truth[a]).total_cmp(&delta_e_76(truth[i], truth[b])))
        .unwrap_or(i);
    delta_e_76(out[i], out[closest]) - delta_e_76(truth[i], truth[closest]) > ZIPPER_RISE
}

fn lab_plane(rgb: &[f32]) -> Vec<[f64; 3]> {
    rgb.as_chunks::<3>()
        .0
        .iter()
        .map(|px| linear_rgb_to_lab(px.map(|v| f64::from(v).clamp(0.0, 1.0))))
        .collect()
}

fn delta_e_76(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(p, q)| (p - q).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn srgb(linear: f32) -> f64 {
    let v = f64::from(linear).clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}
