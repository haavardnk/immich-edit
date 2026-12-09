mod stages;
pub(crate) mod stencils;
mod window;

use super::tiles::tiles;
use super::xtrans::{XTRANS_DIM, XTRANS_LEN, xtrans_channel};
use rayon::prelude::*;
use stages::{interpolate, store};
use window::{Kernels, Window};

const TILE: usize = 192;
pub const BORDER: usize = 12;
const WINDOW: usize = TILE + 2 * BORDER;

pub fn markesteijn(
    data: &[f32],
    w: usize,
    h: usize,
    pattern: &[u8; XTRANS_LEN],
    gains: [f32; 3],
) -> Vec<f32> {
    if w < XTRANS_DIM || h < XTRANS_DIM {
        return neighbour_means(data, w, h, pattern);
    }
    let kernels = Kernels::new(pattern, WINDOW);
    let unscale = gains.map(|g| 1.0 / g);
    let mut out = vec![0.0f32; w * h * 3];
    tiles(&mut out, w, TILE).into_par_iter().for_each_init(
        || Window::new(WINDOW),
        |window, mut tile| {
            window.load(data, (w, h), tile.origin, tile.size(), (pattern, gains));
            interpolate(window, &kernels);
            store(window, unscale, &mut tile.rows);
        },
    );
    out
}

fn neighbour_means(data: &[f32], w: usize, h: usize, pattern: &[u8; XTRANS_LEN]) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h * 3];
    for (i, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let (x, y) = (i % w, i / w);
        let mut sum = [0.0f32; 3];
        let mut count = [0.0f32; 3];
        for ny in y.saturating_sub(2)..(y + 3).min(h) {
            for nx in x.saturating_sub(2)..(x + 3).min(w) {
                let c = xtrans_channel(pattern, nx, ny);
                sum[c] += data[ny * w + nx];
                count[c] += 1.0;
            }
        }
        let own = xtrans_channel(pattern, x, y);
        *px = [0, 1, 2].map(|c| match c {
            _ if c == own => data[i],
            _ if count[c] > 0.0 => sum[c] / count[c],
            _ => 0.0,
        });
    }
    out
}

#[cfg(test)]
mod tests;
