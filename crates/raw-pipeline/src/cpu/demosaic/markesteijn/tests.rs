use super::super::xtrans::tests::{XTRANS, shifted_xtrans};
use super::super::xtrans::{XTRANS_LEN, parse_xtrans, xtrans_channel};
use super::stages::{interpolate, store};
use super::stencils::Stencils;
use super::window::{Kernels, Window};
use super::{BORDER, TILE, markesteijn};

const GAINS: [f32; 3] = [2.1, 1.0, 1.6];
const SHIFTS: [(usize, usize); 4] = [(0, 0), (1, 0), (3, 2), (5, 5)];

fn pattern(sx: usize, sy: usize) -> [u8; XTRANS_LEN] {
    parse_xtrans(&shifted_xtrans(sx, sy)).expect("shifted pattern")
}

fn flat(color: [f32; 3], w: usize, h: usize, pattern: &[u8; XTRANS_LEN]) -> Vec<f32> {
    Vec::from_fn(w * h, |i| {
        color[xtrans_channel(pattern, i % w, i / w)] / GAINS[xtrans_channel(pattern, i % w, i / w)]
    })
}

fn noise(w: usize, h: usize) -> Vec<f32> {
    Vec::from_fn(w * h, |i| {
        ((i as u32).wrapping_mul(2_654_435_761) >> 12) as f32 / 1_048_576.0
    })
}

fn single_window(data: &[f32], w: usize, h: usize, pattern: &[u8; XTRANS_LEN]) -> Vec<f32> {
    let side = w.max(h) + 2 * BORDER;
    let mut window = Window::new(side);
    window.load(data, (w, h), (0, 0), (w, h), (pattern, GAINS));
    interpolate(&mut window, &Kernels::new(pattern, side));
    let mut out = vec![0.0; w * h * 3];
    store(
        &mut window,
        GAINS.map(|g| 1.0 / g),
        &mut out.chunks_mut(w * 3).collect::<Vec<_>>(),
    );
    out
}

#[test]
fn markesteijn_reconstructs_flat_colour_to_the_edges() {
    let (w, h) = (TILE + 41, 37);
    let color = [0.7f32, 0.4, 0.15];
    for (sx, sy) in SHIFTS {
        let pattern = pattern(sx, sy);
        let out = markesteijn(&flat(color, w, h, &pattern), w, h, &pattern, GAINS);
        if let Some((i, v)) = out
            .iter()
            .enumerate()
            .find(|&(i, v)| (v * GAINS[i % 3] - color[i % 3]).abs() > 1e-5)
        {
            panic!(
                "shift {sx},{sy}: channel {} of pixel {} is {v}",
                i % 3,
                i / 3
            );
        }
    }
}

#[test]
fn markesteijn_keeps_highlight_headroom() {
    let (w, h) = (48, 42);
    let pattern = pattern(0, 0);
    let out = markesteijn(&flat([2.5; 3], w, h, &pattern), w, h, &pattern, GAINS);
    if let Some((i, v)) = out
        .iter()
        .enumerate()
        .find(|&(i, v)| (v * GAINS[i % 3] - 2.5).abs() > 1e-4)
    {
        panic!("channel {} of pixel {} is {v}", i % 3, i / 3);
    }
}

#[test]
fn tiles_match_one_window_over_the_whole_frame_bit_for_bit() {
    let (w, h) = (2 * TILE + 37, TILE + 29);
    let data = noise(w, h);
    for (sx, sy) in SHIFTS {
        let pattern = pattern(sx, sy);
        let tiled = markesteijn(&data, w, h, &pattern, GAINS);
        let whole = single_window(&data, w, h, &pattern);
        if let Some(i) = (0..tiled.len()).find(|&i| tiled[i].to_bits() != whole[i].to_bits()) {
            panic!(
                "shift {sx},{sy}: pixel {} channel {} tiled {} whole {}",
                i / 3,
                i % 3,
                tiled[i],
                whole[i]
            );
        }
    }
}

#[test]
fn every_stencil_is_a_weighted_mean() {
    for (sx, sy) in SHIFTS {
        let stencils = Stencils::new(&pattern(sx, sy));
        let families = stencils
            .green
            .iter()
            .flatten()
            .chain(stencils.chroma.iter().flatten().flatten());
        for taps in families {
            let total: f32 = taps.iter().map(|t| t.weight).sum();
            if (total - 1.0).abs() > 1e-5 {
                panic!("shift {sx},{sy}: weights sum to {total} in {taps:?}");
            }
        }
    }
}

#[test]
fn a_frame_under_one_period_keeps_its_own_samples() {
    let pattern = parse_xtrans(XTRANS).expect("valid pattern");
    let (w, h) = (5, 4);
    let data = noise(w, h);
    let out = markesteijn(&data, w, h, &pattern, GAINS);
    for (i, &v) in data.iter().enumerate() {
        let own = xtrans_channel(&pattern, i % w, i / w);
        if out[i * 3 + own] != v || out[i * 3..][..3].iter().any(|c| !c.is_finite()) {
            panic!("pixel {i}: {:?} from {v}", &out[i * 3..][..3]);
        }
    }
}

#[test]
fn every_stencil_fits_the_gpu_slots() {
    for (sx, sy) in SHIFTS {
        let stencils = Stencils::new(&pattern(sx, sy));
        let widest = stencils
            .green
            .iter()
            .flatten()
            .chain(stencils.chroma.iter().flatten().flatten())
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        if widest > super::stencils::SLOTS {
            panic!("shift {sx},{sy}: a stencil has {widest} taps");
        }
    }
}
