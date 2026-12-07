use super::super::bayer::{bilinear, cfa_channel, parse_cfa};
use super::stages::interpolate;
use super::window::Window;
use super::{BORDER, TILE, rcd};

const PATTERNS: [&str; 4] = ["RGGB", "BGGR", "GRBG", "GBRG"];
const GAINS: [f32; 3] = [2.1, 1.0, 1.6];

fn bayer(color: [f32; 3], w: usize, h: usize, pattern: &str) -> Vec<f32> {
    let cfa = parse_cfa(pattern);
    Vec::from_fn(w * h, |i| color[cfa_channel(&cfa, i % w, i / w)])
}

fn noise(w: usize, h: usize) -> Vec<f32> {
    Vec::from_fn(w * h, |i| {
        ((i as u32).wrapping_mul(2_654_435_761) >> 12) as f32 / 1_048_576.0
    })
}

fn single_window(data: &[f32], w: usize, h: usize, pattern: &str) -> Vec<f32> {
    let mut window = Window::new((w + 2 * BORDER) * (h + 2 * BORDER));
    window.load(data, (w, h), (0, 0), (w, h), (parse_cfa(pattern), GAINS));
    interpolate(&mut window);
    let mut out = vec![0.0; w * h * 3];
    window.store(&mut out.chunks_mut(w * 3).collect::<Vec<_>>());
    out
}

#[test]
fn rcd_reconstructs_flat_colour_to_the_edges() {
    let (w, h) = (37, 29);
    for pattern in PATTERNS {
        let color = [0.7f32, 0.4, 0.15];
        let out = rcd(&bayer(color, w, h, pattern), w, h, pattern, GAINS);
        if let Some((i, v)) = out
            .iter()
            .enumerate()
            .find(|&(i, v)| (v - color[i % 3]).abs() > 1e-5)
        {
            panic!("{pattern}: channel {} of pixel {} is {v}", i % 3, i / 3);
        }
    }
}

#[test]
fn rcd_preserves_highlight_headroom() {
    let (w, h) = (24, 24);
    let out = rcd(&bayer([2.5; 3], w, h, "RGGB"), w, h, "RGGB", GAINS);
    if let Some(v) = out.iter().find(|v| (**v - 2.5).abs() > 1e-4) {
        panic!("headroom lost: {v}");
    }
}

#[test]
fn tiles_match_one_window_over_the_whole_frame_bit_for_bit() {
    let (w, h) = (2 * TILE + 27, TILE + 51);
    let data = noise(w, h);
    for pattern in PATTERNS {
        if rcd(&data, w, h, pattern, GAINS) != single_window(&data, w, h, pattern) {
            panic!("{pattern}: tiled output differs from a single window");
        }
    }
}

#[test]
fn frames_smaller_than_the_border_fall_back_to_bilinear() {
    let (w, h) = (BORDER, 40);
    let data = noise(w, h);
    if rcd(&data, w, h, "RGGB", GAINS) != bilinear(&data, w, h, "RGGB") {
        panic!("small frame did not fall back to bilinear");
    }
}
