mod stages;
mod window;

use super::bayer::{bilinear, parse_cfa};
use super::tiles::tiles;
use rayon::prelude::*;
use stages::interpolate;
use window::Window;

const TILE: usize = 192;
pub const BORDER: usize = 10;
const WINDOW: usize = TILE + 2 * BORDER;

pub fn rcd(data: &[f32], w: usize, h: usize, cfa_pattern: &str, gains: [f32; 3]) -> Vec<f32> {
    if w <= BORDER || h <= BORDER {
        return bilinear(data, w, h, cfa_pattern);
    }
    let cfa = parse_cfa(cfa_pattern);
    let mut out = vec![0.0f32; w * h * 3];
    tiles(&mut out, w, TILE).into_par_iter().for_each_init(
        || Window::new(WINDOW * WINDOW),
        |window, mut tile| {
            window.load(data, (w, h), tile.origin, tile.size(), (cfa, gains));
            interpolate(window);
            window.store(&mut tile.rows);
        },
    );
    out
}

#[cfg(test)]
mod tests;
