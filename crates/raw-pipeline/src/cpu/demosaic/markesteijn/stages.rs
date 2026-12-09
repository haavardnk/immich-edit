use super::window::{Dense, Kernels, Window, unscale_and_clamp};
use multiversion::multiversion;

const GREEN_MARGIN: usize = 4;
const CHROMA_MARGIN: usize = 8;
const DERIVATIVE_MARGIN: usize = 9;
const HOMOGENEITY_MARGIN: usize = 10;
const THRESHOLD: f32 = 16.0;
const DIRECTIONS: [(isize, isize); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];

pub(super) fn interpolate(win: &mut Window, kernels: &Kernels) {
    green_bounds(win, kernels);
    for d in 0..4 {
        directional_green(win, &kernels.green[d], d);
        colour_difference(win, d);
        chroma(win, &kernels.chroma[d], d);
        derivative(win, d);
    }
    homogeneity(win);
    vote(win);
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn green_bounds(win: &mut Window, kernels: &Kernels) {
    let n = win.width(0);
    for (y, b) in win.rows(0) {
        let mask = &kernels.green_row(y)[..n];
        let cfa = &win.cfa[b..][..n];
        let [lows, highs, _] = &mut win.scratch;
        for k in 0..n {
            let green = mask[k] > 0.0;
            lows[b + k] = if green { cfa[k] } else { f32::INFINITY };
            highs[b + k] = if green { cfa[k] } else { f32::NEG_INFINITY };
        }
    }
    let ww = win.ww as isize;
    let n = win.width(1);
    for (_, b) in win.rows(1) {
        let [lows, highs, _] = &win.scratch;
        let low = &mut win.low[b..][..n];
        let high = &mut win.high[b..][..n];
        low.copy_from_slice(at(lows, b, 0, n));
        high.copy_from_slice(at(highs, b, 0, n));
        for offset in neighbours(ww).into_iter().filter(|&o| o != 0) {
            let lo = at(lows, b, offset, n);
            let hi = at(highs, b, offset, n);
            for k in 0..n {
                low[k] = low[k].min(lo[k]);
                high[k] = high[k].max(hi[k]);
            }
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn directional_green(win: &mut Window, dense: &Dense, d: usize) {
    let ww = win.ww as isize;
    let n = win.width(GREEN_MARGIN);
    for (y, b) in win.rows(GREEN_MARGIN) {
        let out = &mut win.green[d][b..][..n];
        out.fill(0.0);
        for lane in dense.taps(y) {
            let (dx, dy) = lane.offset;
            let weight = &lane.weights[GREEN_MARGIN..][..n];
            let src = at(&win.cfa, b, dy as isize * ww + dx as isize, n);
            for k in 0..n {
                out[k] += weight[k] * src[k];
            }
        }
        let low = &win.low[b..][..n];
        let high = &win.high[b..][..n];
        for k in 0..n {
            out[k] = out[k].max(low[k]).min(high[k]);
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn colour_difference(win: &mut Window, d: usize) {
    let n = win.width(GREEN_MARGIN);
    for (_, b) in win.rows(GREEN_MARGIN) {
        let cfa = &win.cfa[b..][..n];
        let green = &win.green[d][b..][..n];
        let diff = &mut win.scratch[0][b..][..n];
        for k in 0..n {
            diff[k] = cfa[k] - green[k];
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn chroma(win: &mut Window, dense: &[Dense; 2], d: usize) {
    let ww = win.ww as isize;
    let n = win.width(CHROMA_MARGIN);
    for (y, b) in win.rows(CHROMA_MARGIN) {
        let green = &win.green[d][b..][..n];
        for (c, kernel) in dense.iter().enumerate() {
            let out = if c == 0 {
                &mut win.red[d][b..][..n]
            } else {
                &mut win.blue[d][b..][..n]
            };
            out.copy_from_slice(green);
            for lane in kernel.taps(y) {
                let (dx, dy) = lane.offset;
                let weight = &lane.weights[CHROMA_MARGIN..][..n];
                let src = at(&win.scratch[0], b, dy as isize * ww + dx as isize, n);
                for k in 0..n {
                    out[k] += weight[k] * src[k];
                }
            }
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn derivative(win: &mut Window, d: usize) {
    let n = win.width(CHROMA_MARGIN);
    for (_, b) in win.rows(CHROMA_MARGIN) {
        let red = &win.red[d][b..][..n];
        let green = &win.green[d][b..][..n];
        let blue = &win.blue[d][b..][..n];
        let [luma, pb, pr] = &mut win.scratch;
        for k in 0..n {
            let r = red[k].max(0.0).sqrt();
            let g = green[k].max(0.0).sqrt();
            let bl = blue[k].max(0.0).sqrt();
            let y = 0.2627 * r + 0.6780 * g + 0.0593 * bl;
            luma[b + k] = y;
            pb[b + k] = (bl - y) * 0.5643;
            pr[b + k] = (r - y) * 0.6781;
        }
    }
    let (dx, dy) = DIRECTIONS[d];
    let step = dy * win.ww as isize + dx;
    let n = win.width(DERIVATIVE_MARGIN);
    for (_, b) in win.rows(DERIVATIVE_MARGIN) {
        let out = &mut win.drv[d][b..][..n];
        out.fill(0.0);
        for plane in &win.scratch {
            let centre = at(plane, b, 0, n);
            let ahead = at(plane, b, step, n);
            let behind = at(plane, b, -step, n);
            for k in 0..n {
                let curve = 2.0 * centre[k] - ahead[k] - behind[k];
                out[k] += curve * curve;
            }
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn homogeneity(win: &mut Window) {
    let ww = win.ww as isize;
    let n = win.width(HOMOGENEITY_MARGIN);
    for (_, b) in win.rows(HOMOGENEITY_MARGIN) {
        let threshold = &mut win.scratch[0][b..][..n];
        threshold.copy_from_slice(&win.drv[0][b..][..n]);
        for plane in &win.drv[1..] {
            let drv = &plane[b..][..n];
            for k in 0..n {
                threshold[k] = threshold[k].min(drv[k]);
            }
        }
        for v in threshold.iter_mut() {
            *v *= THRESHOLD;
        }
        for (homo, drv) in win.homo.iter_mut().zip(&win.drv) {
            let out = &mut homo[b..][..n];
            out.fill(0.0);
            for offset in neighbours(ww) {
                let near = at(drv, b, offset, n);
                for k in 0..n {
                    out[k] += if near[k] <= threshold[k] { 1.0 } else { 0.0 };
                }
            }
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn vote(win: &mut Window) {
    let ww = win.ww as isize;
    let across = win.width(super::BORDER);
    for d in 0..4 {
        for (_, b) in win.rows(HOMOGENEITY_MARGIN) {
            let row = &mut win.scratch[0][b + 2..][..across];
            let homo = &win.homo[d];
            row.fill(0.0);
            for dx in 0..5 {
                let src = &homo[b + dx..][..across];
                for k in 0..across {
                    row[k] += src[k];
                }
            }
        }
        for (_, b) in win.rows(super::BORDER) {
            let out = &mut win.drv[d][b..][..across];
            out.fill(0.0);
            for dy in -2..=2isize {
                let src = at(&win.scratch[0], b, dy * ww, across);
                for k in 0..across {
                    out[k] += src[k];
                }
            }
        }
    }
}

pub(super) fn store(win: &mut Window, unscale: [f32; 3], rows: &mut [&mut [f32]]) {
    select(win);
    let border = super::BORDER;
    let [red, green, blue] = &win.scratch;
    for (y, dst) in rows.iter_mut().enumerate() {
        let b = (y + border) * win.ww + border;
        let rgb = [&red[b..], &green[b..], &blue[b..]];
        for (x, px) in dst.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            *px = [0, 1, 2].map(|c| unscale_and_clamp(rgb[c][x], unscale[c]));
        }
    }
}

#[multiversion(targets("x86_64+avx2", "x86_64+sse4.2"))]
fn select(win: &mut Window) {
    let n = win.width(super::BORDER);
    for (_, b) in win.rows(super::BORDER) {
        let sums = [0, 1, 2, 3].map(|d| &win.drv[d][b..][..n]);
        let reds = [0, 1, 2, 3].map(|d| &win.red[d][b..][..n]);
        let greens = [0, 1, 2, 3].map(|d| &win.green[d][b..][..n]);
        let blues = [0, 1, 2, 3].map(|d| &win.blue[d][b..][..n]);
        let [red, green, blue] = &mut win.scratch;
        let (red, green, blue) = (
            &mut red[b..][..n],
            &mut green[b..][..n],
            &mut blue[b..][..n],
        );
        for k in 0..n {
            let best = sums[0][k].max(sums[1][k]).max(sums[2][k]).max(sums[3][k]);
            let keep = best - (best * 0.125).floor();
            let mut acc = [0.0f32; 3];
            let mut count = 0.0f32;
            for d in 0..4 {
                let take = if sums[d][k] >= keep { 1.0 } else { 0.0 };
                acc[0] += take * reds[d][k];
                acc[1] += take * greens[d][k];
                acc[2] += take * blues[d][k];
                count += take;
            }
            red[k] = acc[0] / count;
            green[k] = acc[1] / count;
            blue[k] = acc[2] / count;
        }
    }
}

fn neighbours(ww: isize) -> [isize; 9] {
    [-ww - 1, -ww, -ww + 1, -1, 0, 1, ww - 1, ww, ww + 1]
}

fn at(plane: &[f32], base: usize, offset: isize, n: usize) -> &[f32] {
    &plane[base.wrapping_add_signed(offset)..][..n]
}
