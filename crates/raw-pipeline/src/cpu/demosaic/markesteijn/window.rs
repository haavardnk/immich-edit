use super::super::xtrans::{XTRANS_DIM, XTRANS_LEN, xtrans_channel};
use super::BORDER;
use super::stencils::{Stencils, Tap};
use crate::tone::shared::RAW_LINEAR_CEILING;

pub(super) struct Lane {
    pub(super) offset: (i32, i32),
    pub(super) weights: Vec<f32>,
}

pub(super) struct Dense {
    rows: [Vec<Lane>; XTRANS_DIM],
}

impl Dense {
    fn new(lane: usize, by_phase: impl Fn(usize) -> Vec<Tap>) -> Self {
        let stencils: Vec<Vec<Tap>> = Vec::from_fn(XTRANS_LEN, by_phase);
        Self {
            rows: std::array::from_fn(|row_phase| {
                let phases = &stencils[row_phase * XTRANS_DIM..][..XTRANS_DIM];
                let mut offsets: Vec<(i32, i32)> =
                    phases.iter().flatten().map(|t| (t.dx, t.dy)).collect();
                offsets.sort_by_key(|&(dx, dy)| (dy, dx));
                offsets.dedup();
                offsets
                    .into_iter()
                    .map(|offset| {
                        let weights = Vec::from_fn(lane, |x| {
                            phases[x % XTRANS_DIM]
                                .iter()
                                .find(|t| (t.dx, t.dy) == offset)
                                .map_or(0.0, |t| t.weight)
                        });
                        Lane { offset, weights }
                    })
                    .collect()
            }),
        }
    }

    pub(super) fn taps(&self, y: usize) -> &[Lane] {
        &self.rows[y % XTRANS_DIM]
    }
}

pub(super) struct Kernels {
    pub(super) green: [Dense; 4],
    pub(super) chroma: [[Dense; 2]; 4],
    pub(super) is_green: Vec<f32>,
    lane: usize,
}

impl Kernels {
    pub(super) fn new(pattern: &[u8; XTRANS_LEN], lane: usize) -> Self {
        let stencils = Stencils::new(pattern);
        Self {
            green: std::array::from_fn(|d| {
                Dense::new(lane, |phase| stencils.green[phase][d].clone())
            }),
            chroma: std::array::from_fn(|d| {
                std::array::from_fn(|c| {
                    Dense::new(lane, |phase| stencils.chroma[phase][d][c].clone())
                })
            }),
            is_green: Vec::from_fn(XTRANS_DIM * lane, |i| {
                let channel = xtrans_channel(pattern, i % lane, i / lane);
                if channel == 1 { 1.0 } else { 0.0 }
            }),
            lane,
        }
    }

    pub(super) fn green_row(&self, y: usize) -> &[f32] {
        &self.is_green[(y % XTRANS_DIM) * self.lane..][..self.lane]
    }
}

pub(super) struct Window {
    pub(super) ww: usize,
    pub(super) wh: usize,
    pub(super) cfa: Vec<f32>,
    pub(super) low: Vec<f32>,
    pub(super) high: Vec<f32>,
    pub(super) scratch: [Vec<f32>; 3],
    pub(super) green: [Vec<f32>; 4],
    pub(super) red: [Vec<f32>; 4],
    pub(super) blue: [Vec<f32>; 4],
    pub(super) drv: [Vec<f32>; 4],
    pub(super) homo: [Vec<f32>; 4],
    cols: Vec<usize>,
}

impl Window {
    pub(super) fn new(side: usize) -> Self {
        let plane = || vec![0.0f32; side * side];
        Self {
            ww: 0,
            wh: 0,
            cfa: plane(),
            low: plane(),
            high: plane(),
            scratch: std::array::from_fn(|_| plane()),
            green: std::array::from_fn(|_| plane()),
            red: std::array::from_fn(|_| plane()),
            blue: std::array::from_fn(|_| plane()),
            drv: std::array::from_fn(|_| plane()),
            homo: std::array::from_fn(|_| plane()),
            cols: Vec::with_capacity(side),
        }
    }

    pub(super) fn load(
        &mut self,
        data: &[f32],
        (w, h): (usize, usize),
        (tx, ty): (usize, usize),
        (tw, th): (usize, usize),
        (pattern, gains): (&[u8; XTRANS_LEN], [f32; 3]),
    ) {
        self.ww = tw + 2 * BORDER;
        self.wh = th + 2 * BORDER;
        self.cols.clear();
        self.cols
            .extend((0..self.ww).map(|x| in_phase(tx as isize + x as isize - BORDER as isize, w)));
        let inside = BORDER.saturating_sub(tx)..self.ww.min(w + BORDER - tx);
        let from = tx + inside.start - BORDER;
        for y in 0..self.wh {
            let src = &data[in_phase(ty as isize + y as isize - BORDER as isize, h) * w..][..w];
            let row = &mut self.cfa[y * self.ww..][..self.ww];
            row[inside.clone()].copy_from_slice(&src[from..from + inside.len()]);
            for x in (0..inside.start).chain(inside.end..self.ww) {
                row[x] = src[self.cols[x]];
            }
            for (x, v) in row.iter_mut().enumerate() {
                *v = v.max(0.0) * gains[xtrans_channel(pattern, x, y)];
            }
        }
    }

    pub(super) fn rows(&self, margin: usize) -> impl Iterator<Item = (usize, usize)> + use<> {
        let ww = self.ww;
        (margin..self.wh - margin).map(move |y| (y, y * ww + margin))
    }

    pub(super) fn width(&self, margin: usize) -> usize {
        self.ww - 2 * margin
    }
}

pub(super) fn unscale_and_clamp(value: f32, unscale: f32) -> f32 {
    (value * unscale).clamp(0.0, RAW_LINEAR_CEILING)
}

pub(super) fn in_phase(i: isize, n: usize) -> usize {
    let period = XTRANS_DIM as isize;
    let n = n as isize;
    if i < 0 {
        (i + period * ((period - 1 - i) / period)) as usize
    } else if i >= n {
        (i - period * ((i - n) / period + 1)) as usize
    } else {
        i as usize
    }
}
