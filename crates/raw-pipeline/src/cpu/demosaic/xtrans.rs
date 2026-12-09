use crate::tone::shared::RAW_LINEAR_CEILING;
use rayon::prelude::*;

pub(super) const XTRANS_DIM: usize = 6;
pub(super) const XTRANS_LEN: usize = XTRANS_DIM * XTRANS_DIM;

const GREEN_NEIGHBORS: [(i32, i32, f32); 8] = [
    (-1, 0, 1.0),
    (1, 0, 1.0),
    (0, -1, 1.0),
    (0, 1, 1.0),
    (-1, -1, 0.5),
    (1, -1, 0.5),
    (-1, 1, 0.5),
    (1, 1, 0.5),
];

pub fn parse_xtrans(cfa_pattern: &str) -> Option<[u8; XTRANS_LEN]> {
    let bytes = cfa_pattern.as_bytes();
    if bytes.len() != XTRANS_LEN || bytes.iter().any(|b| !matches!(b, b'R' | b'G' | b'B')) {
        return None;
    }
    let mut pattern = [b'G'; XTRANS_LEN];
    pattern.copy_from_slice(bytes);
    Some(pattern)
}

pub(super) fn xtrans_channel(pattern: &[u8; XTRANS_LEN], x: usize, y: usize) -> usize {
    match pattern[(y % XTRANS_DIM) * XTRANS_DIM + x % XTRANS_DIM] {
        b'R' => 0,
        b'B' => 2,
        _ => 1,
    }
}

struct XtransMosaic<'a> {
    data: &'a [f32],
    w: usize,
    h: usize,
    pattern: &'a [u8; XTRANS_LEN],
    gains: [f32; 3],
    taps: XtransTaps,
}

impl XtransMosaic<'_> {
    fn green(&self) -> Vec<f32> {
        let mut green = vec![0.0f32; self.w * self.h];
        green
            .par_chunks_mut(self.w)
            .enumerate()
            .for_each(|(y, row)| self.green_row(y, row));
        green
    }

    fn green_row(&self, y: usize, row: &mut [f32]) {
        let &Self {
            data,
            w,
            h,
            pattern,
            ..
        } = self;
        let interior_y = y >= 1 && y + 1 < h;
        for (x, slot) in row.iter_mut().enumerate() {
            let i = y * w + x;
            if xtrans_channel(pattern, x, y) == 1 {
                *slot = data[i];
                continue;
            }
            let (sum, weight) = if interior_y && x >= 1 && x + 1 < w {
                self.taps.green[xtrans_phase(x, y)].iter().fold(
                    (0.0f32, 0.0f32),
                    |(sum, weight), &(offset, wgt)| {
                        (
                            sum + data[i.wrapping_add_signed(offset)] * wgt,
                            weight + wgt,
                        )
                    },
                )
            } else {
                xtrans_green_edge(data, w, h, pattern, x, y)
            };
            *slot = if weight > 0.0 {
                (sum / weight).clamp(0.0, RAW_LINEAR_CEILING)
            } else {
                data[i]
            };
        }
    }

    fn rgb_row(&self, green: &[f32], y: usize, row: &mut [f32]) {
        let &Self {
            data,
            w,
            h,
            pattern,
            gains,
            ..
        } = self;
        let interior_y = y >= 2 && y + 2 < h;
        for (x, px) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let i = y * w + x;
            let own = xtrans_channel(pattern, x, y);
            px[1] = green[i];
            if own != 1 {
                px[own] = data[i];
            }
            let interior = interior_y && x >= 2 && x + 2 < w;
            for (slot, ch) in [(0usize, 0usize), (1, 2)] {
                if ch == own {
                    continue;
                }
                let gain = gains[ch];
                let chroma = if interior {
                    let (sum, weight) = self.taps.chroma[xtrans_phase(x, y)][slot].iter().fold(
                        (0.0f32, 0.0f32),
                        |(sum, weight), &(offset, wgt)| {
                            let n = i.wrapping_add_signed(offset);
                            (sum + (data[n] * gain - green[n]) * wgt, weight + wgt)
                        },
                    );
                    if weight > 0.0 { sum / weight } else { 0.0 }
                } else {
                    xtrans_chroma(data, green, (w, h), pattern, (x, y), (ch, gain))
                };
                px[ch] = ((green[i] + chroma) / gain).clamp(0.0, RAW_LINEAR_CEILING);
            }
        }
    }
}

fn xtrans_green_edge(
    data: &[f32],
    w: usize,
    h: usize,
    pattern: &[u8; XTRANS_LEN],
    x: usize,
    y: usize,
) -> (f32, f32) {
    let mut sum = 0.0f32;
    let mut weight = 0.0f32;
    for (dx, dy, wgt) in GREEN_NEIGHBORS {
        let nx = x as i32 + dx;
        let ny = y as i32 + dy;
        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
            continue;
        }
        let nx = nx as usize;
        let ny = ny as usize;
        if xtrans_channel(pattern, nx, ny) != 1 {
            continue;
        }
        sum += data[ny * w + nx] * wgt;
        weight += wgt;
    }
    (sum, weight)
}

fn xtrans_phase(x: usize, y: usize) -> usize {
    (y % XTRANS_DIM) * XTRANS_DIM + x % XTRANS_DIM
}

struct XtransTaps {
    green: Vec<Vec<(isize, f32)>>,
    chroma: Vec<[Vec<(isize, f32)>; 2]>,
}

impl XtransTaps {
    fn new(pattern: &[u8; XTRANS_LEN], w: usize) -> Self {
        let offset = |dx: i32, dy: i32| dy as isize * w as isize + dx as isize;
        let channel_at = |phase: usize, dx: i32, dy: i32| {
            let x = (phase % XTRANS_DIM) as i32 + dx + XTRANS_DIM as i32;
            let y = (phase / XTRANS_DIM) as i32 + dy + XTRANS_DIM as i32;
            xtrans_channel(pattern, x as usize, y as usize)
        };
        let green = Vec::from_fn(XTRANS_LEN, |phase| {
            GREEN_NEIGHBORS
                .iter()
                .filter(|&&(dx, dy, _)| channel_at(phase, dx, dy) == 1)
                .map(|&(dx, dy, wgt)| (offset(dx, dy), wgt))
                .collect()
        });
        let window = (-2i32..=2).flat_map(|dy| (-2i32..=2).map(move |dx| (dx, dy)));
        let chroma = Vec::from_fn(XTRANS_LEN, |phase| {
            [0usize, 2].map(|ch| {
                window
                    .clone()
                    .filter(|&(dx, dy)| channel_at(phase, dx, dy) == ch)
                    .map(|(dx, dy)| (offset(dx, dy), 1.0 / ((dx * dx + dy * dy) as f32)))
                    .collect()
            })
        });
        Self { green, chroma }
    }
}

fn xtrans_chroma(
    data: &[f32],
    green: &[f32],
    dim: (usize, usize),
    pattern: &[u8; XTRANS_LEN],
    pos: (usize, usize),
    (ch, gain): (usize, f32),
) -> f32 {
    let (w, h) = dim;
    let (x, y) = pos;
    let mut sum = 0.0f32;
    let mut weight = 0.0f32;
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let nx = nx as usize;
            let ny = ny as usize;
            if xtrans_channel(pattern, nx, ny) != ch {
                continue;
            }
            let wgt = 1.0 / ((dx * dx + dy * dy) as f32);
            let n = ny * w + nx;
            sum += (data[n] * gain - green[n]) * wgt;
            weight += wgt;
        }
    }
    if weight > 0.0 { sum / weight } else { 0.0 }
}

pub fn xtrans(
    data: &[f32],
    w: usize,
    h: usize,
    pattern: &[u8; XTRANS_LEN],
    gains: [f32; 3],
) -> Vec<f32> {
    let mosaic = XtransMosaic {
        data,
        w,
        h,
        pattern,
        gains,
        taps: XtransTaps::new(pattern, w),
    };
    let green = mosaic.green();
    let mut out = vec![0.0f32; w * h * 3];
    out.par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| mosaic.rgb_row(&green, y, row));
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const XTRANS: &str = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG";

    const CAMERA_GAINS: [f32; 3] = [2.0, 1.0, 1.5];

    fn xtrans_reference(data: &[f32], w: usize, h: usize, pattern: &[u8; XTRANS_LEN]) -> Vec<f32> {
        let green: Vec<f32> = Vec::from_fn(w * h, |i| {
            let x = i % w;
            let y = i / w;
            if xtrans_channel(pattern, x, y) == 1 {
                return data[i];
            }
            let (sum, weight) = xtrans_green_edge(data, w, h, pattern, x, y);
            if weight > 0.0 {
                (sum / weight).clamp(0.0, RAW_LINEAR_CEILING)
            } else {
                data[i]
            }
        });
        let mut out = vec![0.0; w * h * 3];
        for (i, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let x = i % w;
            let y = i / w;
            let own = xtrans_channel(pattern, x, y);
            px[1] = green[i];
            if own != 1 {
                px[own] = data[i];
            }
            for ch in [0usize, 2].into_iter().filter(|&ch| ch != own) {
                let gain = CAMERA_GAINS[ch];
                let chroma = xtrans_chroma(data, &green, (w, h), pattern, (x, y), (ch, gain));
                px[ch] = ((green[i] + chroma) / gain).clamp(0.0, RAW_LINEAR_CEILING);
            }
        }
        out
    }

    #[test]
    fn xtrans_tap_tables_match_the_per_pixel_formula_bit_for_bit() {
        let w = 29;
        let h = 31;
        let data: Vec<f32> = Vec::from_fn(w * h, |i| {
            ((i as u32).wrapping_mul(2_654_435_761) >> 12) as f32 / 1_048_576.0
        });
        for (sx, sy) in [(0, 0), (1, 0), (3, 2), (5, 5)] {
            let Some(pattern) = parse_xtrans(&shifted_xtrans(sx, sy)) else {
                panic!("shifted pattern {sx},{sy} did not parse");
            };
            if xtrans(&data, w, h, &pattern, CAMERA_GAINS)
                != xtrans_reference(&data, w, h, &pattern)
            {
                panic!("pattern shifted {sx},{sy}: tap tables differ from the per-pixel formula");
            }
        }
    }

    fn xtrans_mosaic(color: [f32; 3], w: usize, h: usize) -> (Vec<f32>, [u8; XTRANS_LEN]) {
        let pattern = parse_xtrans(XTRANS).expect("valid pattern");
        let data = Vec::from_fn(w * h, |i| color[xtrans_channel(&pattern, i % w, i / w)]);
        (data, pattern)
    }

    pub(in crate::cpu::demosaic) fn shifted_xtrans(sx: usize, sy: usize) -> String {
        let pattern = parse_xtrans(XTRANS).expect("valid pattern");
        (0..XTRANS_LEN)
            .map(|i| {
                pattern[((i / XTRANS_DIM + sy) % XTRANS_DIM) * XTRANS_DIM + (i + sx) % XTRANS_DIM]
                    as char
            })
            .collect()
    }

    #[test]
    fn parse_xtrans_rejects_non_xtrans_patterns() {
        for pattern in ["RGGB", "", "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRE"] {
            if parse_xtrans(pattern).is_some() {
                panic!("accepted {pattern}");
            }
        }
    }

    #[test]
    fn xtrans_reconstructs_constant_color() {
        let w = 24;
        let h = 24;
        let color = [0.8f32, 0.5, 0.2];
        let (data, pattern) = xtrans_mosaic(color, w, h);
        let out = xtrans(&data, w, h, &pattern, CAMERA_GAINS);
        if out.len() != w * h * 3 {
            panic!("size mismatch");
        }
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let off = (y * w + x) * 3;
                for c in 0..3 {
                    if (out[off + c] - color[c]).abs() > 1e-4 {
                        panic!("at {x},{y} c{c}: {} want {}", out[off + c], color[c]);
                    }
                }
            }
        }
    }

    #[test]
    fn xtrans_preserves_highlight_headroom() {
        let w = 24;
        let h = 24;
        let (data, pattern) = xtrans_mosaic([2.5, 2.5, 2.5], w, h);
        let out = xtrans(&data, w, h, &pattern, CAMERA_GAINS);
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let off = (y * w + x) * 3;
                for c in 0..3 {
                    if (out[off + c] - 2.5).abs() > 1e-3 {
                        panic!("clamped headroom at {x},{y} c{c}: {}", out[off + c]);
                    }
                }
            }
        }
    }
}
