use super::super::bayer::cfa_channel;
use super::{BORDER, WINDOW};
use crate::tone::shared::RAW_LINEAR_CEILING;

pub(super) struct Window {
    pub(super) pattern: [u8; 4],
    pub(super) unscale: [f32; 3],
    pub(super) ww: usize,
    pub(super) wh: usize,
    pub(super) cfa: Vec<f32>,
    pub(super) hpf_a: Vec<f32>,
    pub(super) hpf_b: Vec<f32>,
    pub(super) vh: Vec<f32>,
    pub(super) lpf_pq: Vec<f32>,
    pub(super) green: Vec<f32>,
    pub(super) red: Vec<f32>,
    pub(super) blue: Vec<f32>,
    pub(super) scratch: Vec<f32>,
    pub(super) cols: Vec<usize>,
}

impl Window {
    pub(super) fn new(len: usize) -> Self {
        let plane = || vec![0.0f32; len];
        Self {
            pattern: *b"RGGB",
            unscale: [1.0; 3],
            ww: 0,
            wh: 0,
            cfa: plane(),
            hpf_a: plane(),
            hpf_b: plane(),
            vh: plane(),
            lpf_pq: plane(),
            green: plane(),
            red: plane(),
            blue: plane(),
            scratch: plane(),
            cols: Vec::with_capacity(WINDOW),
        }
    }

    pub(super) fn load(
        &mut self,
        data: &[f32],
        (w, h): (usize, usize),
        (tx, ty): (usize, usize),
        (tw, th): (usize, usize),
        (pattern, gains): ([u8; 4], [f32; 3]),
    ) {
        self.pattern = pattern;
        self.unscale = gains.map(|g| 1.0 / g);
        self.ww = tw + 2 * BORDER;
        self.wh = th + 2 * BORDER;
        self.cols.clear();
        self.cols
            .extend((0..self.ww).map(|x| reflect(tx as isize + x as isize - BORDER as isize, w)));
        let inside = BORDER.saturating_sub(tx)..self.ww.min(w + BORDER - tx);
        let from = tx + inside.start - BORDER;
        for y in 0..self.wh {
            let src = &data[reflect(ty as isize + y as isize - BORDER as isize, h) * w..][..w];
            let row = &mut self.cfa[y * self.ww..][..self.ww];
            row[inside.clone()].copy_from_slice(&src[from..from + inside.len()]);
            for x in (0..inside.start).chain(inside.end..self.ww) {
                row[x] = src[self.cols[x]];
            }
            let gain = [0, 1].map(|x| gains[cfa_channel(&pattern, x, y)]);
            let (pairs, rest) = row.as_chunks_mut::<2>();
            for pair in pairs {
                *pair = [pair[0].max(0.0) * gain[0], pair[1].max(0.0) * gain[1]];
            }
            for v in rest {
                *v = v.max(0.0) * gain[0];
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

    pub(super) fn first_site(&self, y: usize, margin: usize, green: bool) -> usize {
        let first_green = usize::from(cfa_channel(&self.pattern, 0, y) != 1);
        let parity = if green { first_green } else { 1 - first_green };
        (parity ^ margin) & 1
    }

    pub(super) fn store(&self, rows: &mut [&mut [f32]]) {
        for (y, dst) in rows.iter_mut().enumerate() {
            let src = (y + BORDER) * self.ww + BORDER;
            for (x, px) in dst.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                let i = src + x;
                let rgb = [self.red[i], self.green[i], self.blue[i]];
                *px = [0, 1, 2].map(|c| (rgb[c] * self.unscale[c]).clamp(0.0, RAW_LINEAR_CEILING));
            }
        }
    }
}

fn reflect(i: isize, n: usize) -> usize {
    if i < 0 {
        i.unsigned_abs()
    } else if i as usize >= n {
        2 * (n - 1) - i as usize
    } else {
        i as usize
    }
}
