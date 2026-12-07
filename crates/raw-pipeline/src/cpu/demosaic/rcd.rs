mod stages;
mod window;

use super::bayer::{bilinear, parse_cfa};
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
    tiles(&mut out, w).into_par_iter().for_each_init(
        || Window::new(WINDOW * WINDOW),
        |window, mut tile| {
            let size = (tile.rows[0].len() / 3, tile.rows.len());
            window.load(data, (w, h), tile.origin, size, (cfa, gains));
            interpolate(window);
            window.store(&mut tile.rows);
        },
    );
    out
}

struct Tile<'a> {
    origin: (usize, usize),
    rows: Vec<&'a mut [f32]>,
}

fn tiles(out: &mut [f32], w: usize) -> Vec<Tile<'_>> {
    let across = w.div_ceil(TILE);
    let mut tiles: Vec<Tile<'_>> = Vec::new();
    for (y, row) in out.chunks_mut(w * 3).enumerate() {
        for (col, segment) in row.chunks_mut(TILE * 3).enumerate() {
            let k = (y / TILE) * across + col;
            if k == tiles.len() {
                tiles.push(Tile {
                    origin: (col * TILE, y - y % TILE),
                    rows: Vec::with_capacity(TILE),
                });
            }
            tiles[k].rows.push(segment);
        }
    }
    tiles
}

#[cfg(test)]
mod tests;
