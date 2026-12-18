use crate::color::Transfer;
use crate::frame::Pixels;
use crate::hdr::GainPlane;
use crate::hdr::display::Display;
use crate::histogram::{LUMA_SCALE, display_luma, sample_step, weighted_luma};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

mod hdr;

pub const LEVELS: usize = 256;
pub const WAVEFORM_COLUMNS: usize = 512;
pub const PARADE_COLUMNS: usize = 192;
pub const VECTORSCOPE_SIZE: usize = 384;
pub const HDR_ROWS: usize = 100;

pub(crate) const WAVEFORM_CELLS: usize = WAVEFORM_COLUMNS * LEVELS;
pub(crate) const PARADE_CELLS: usize = PARADE_COLUMNS * LEVELS * 3;
pub(crate) const VECTORSCOPE_CELLS: usize = VECTORSCOPE_SIZE * VECTORSCOPE_SIZE;
pub(crate) const SCOPE_CELLS: usize = WAVEFORM_CELLS + PARADE_CELLS + VECTORSCOPE_CELLS;

const CB_DENOM: i32 = 255 * 18_556;
const CR_DENOM: i32 = 255 * 15_748;
const DENSITY_GAMMA: f32 = 1.0 / 2.2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopeGrid {
    pub width: u16,
    pub height: u16,
    pub channels: u8,
    pub max_count: u32,
    pub headroom_stops: f32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScopeGrids {
    pub waveform: ScopeGrid,
    pub parade: ScopeGrid,
    pub vectorscope: ScopeGrid,
}

impl ScopeGrids {
    pub fn from_rgb_u8(pixels: &[u8], width: usize, height: usize) -> Self {
        sdr_counts(pixels, width, height).encode(0.0)
    }

    pub fn with_hdr(
        pixels: Pixels<'_>,
        (width, height): (usize, usize),
        transfer: Transfer,
        plane: &GainPlane,
    ) -> Self {
        let display = Display::new(pixels, transfer);
        let rows = (display.len() / width.max(1)).min(height);
        let band = hdr::Band::new(plane.headroom_stops);
        let counts = accumulate(width, rows, Shape::HDR, |counts, y| {
            for x in 0..width {
                let sample = band.sample(&display, plane, y * width + x);
                counts.add_hdr(x, width, &sample);
            }
        });
        counts.encode(plane.headroom_stops)
    }

    pub(crate) fn from_counts(counts: &[u32]) -> Self {
        let (waveform, rest) = counts.split_at(WAVEFORM_CELLS);
        let (parade, vectorscope) = rest.split_at(PARADE_CELLS);
        encode(
            Shape::SDR,
            [waveform, parade, &vectorscope[..VECTORSCOPE_CELLS]],
            0.0,
        )
    }
}

fn sdr_counts(pixels: &[u8], width: usize, height: usize) -> Counts {
    let rows = (pixels.len() / 3 / width.max(1)).min(height);
    accumulate(width, rows, Shape::SDR, |counts, y| {
        let row = &pixels[y * width * 3..(y + 1) * width * 3];
        for (x, px) in row.as_chunks::<3>().0.iter().enumerate() {
            counts.add_sdr(x, width, *px);
        }
    })
}

pub(crate) fn row_step(width: usize, rows: usize) -> usize {
    sample_step(width * rows)
}

#[derive(Clone, Copy)]
struct Shape {
    band: usize,
    layers: usize,
}

impl Shape {
    const SDR: Self = Self { band: 0, layers: 1 };
    const HDR: Self = Self {
        band: HDR_ROWS,
        layers: 2,
    };

    fn rows(self) -> usize {
        LEVELS + self.band
    }
}

fn accumulate(
    width: usize,
    rows: usize,
    shape: Shape,
    add_row: impl Fn(&mut Counts, usize) + Sync,
) -> Counts {
    if width == 0 || rows == 0 {
        return Counts::zero(shape);
    }
    let step = row_step(width, rows);
    let band = rows.div_ceil(rayon::current_num_threads().max(1)).max(1);
    let starts: Vec<usize> = (0..rows).step_by(band).collect();
    starts
        .into_par_iter()
        .map(|start| {
            let mut counts = Counts::zero(shape);
            for y in (start..(start + band).min(rows)).filter(|y| y % step == 0) {
                add_row(&mut counts, y);
            }
            counts
        })
        .reduce(|| Counts::zero(shape), Counts::merge)
}

struct Counts {
    shape: Shape,
    waveform: Vec<u32>,
    parade: Vec<u32>,
    vectorscope: Vec<u32>,
}

impl Counts {
    fn zero(shape: Shape) -> Self {
        Self {
            shape,
            waveform: vec![0; WAVEFORM_COLUMNS * shape.rows()],
            parade: vec![0; PARADE_COLUMNS * shape.rows() * 3],
            vectorscope: vec![0; VECTORSCOPE_CELLS * shape.layers],
        }
    }

    fn merge(mut self, other: Self) -> Self {
        add_into(&mut self.waveform, &other.waveform);
        add_into(&mut self.parade, &other.parade);
        add_into(&mut self.vectorscope, &other.vectorscope);
        self
    }

    fn row(&self, level: Level) -> usize {
        match level {
            Level::Sdr(v) => self.shape.band + LEVELS - 1 - usize::from(v),
            Level::Above(bin) => self.shape.band - 1 - bin,
        }
    }

    fn plot(&mut self, x: usize, width: usize, luma: Level, channels: [Level; 3]) {
        let row = self.row(luma);
        self.waveform[row * WAVEFORM_COLUMNS + x * WAVEFORM_COLUMNS / width] += 1;
        let column = x * PARADE_COLUMNS / width;
        for (c, level) in channels.into_iter().enumerate() {
            let row = self.row(level);
            self.parade[(row * PARADE_COLUMNS + column) * 3 + c] += 1;
        }
    }

    fn add_sdr(&mut self, x: usize, width: usize, [r, g, b]: [u8; 3]) {
        let luma = Level::Sdr(display_luma(r, g, b) as u8);
        self.plot(x, width, luma, [r, g, b].map(Level::Sdr));
        let (vx, vy) = vectorscope_cell(r, g, b);
        self.vectorscope[vy * VECTORSCOPE_SIZE + vx] += 1;
    }

    fn add_hdr(&mut self, x: usize, width: usize, sample: &hdr::Sample) {
        self.plot(x, width, sample.luma, sample.channels);
        let [r, g, b] = sample.sdr;
        let (vx, vy) = vectorscope_cell(r, g, b);
        let cell = vy * VECTORSCOPE_SIZE + vx;
        self.vectorscope[cell] += 1;
        if sample.above_white {
            self.vectorscope[VECTORSCOPE_CELLS + cell] += 1;
        }
    }

    fn encode(&self, headroom_stops: f32) -> ScopeGrids {
        encode(
            self.shape,
            [&self.waveform, &self.parade, &self.vectorscope],
            headroom_stops,
        )
    }
}

fn encode(
    shape: Shape,
    [waveform, parade, vectorscope]: [&[u32]; 3],
    headroom_stops: f32,
) -> ScopeGrids {
    let rows = shape.rows();
    let grid = |counts: &[u32], width: usize, height: usize, channels: usize| ScopeGrid {
        headroom_stops,
        ..encode_grid(counts, width, height, channels)
    };
    ScopeGrids {
        waveform: grid(waveform, WAVEFORM_COLUMNS, rows, 1),
        parade: grid(parade, PARADE_COLUMNS, rows, 3),
        vectorscope: ScopeGrid {
            headroom_stops,
            ..encode_layers(vectorscope, shape.layers)
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Level {
    Sdr(u8),
    Above(usize),
}

fn add_into(target: &mut [u32], source: &[u32]) {
    target
        .iter_mut()
        .zip(source)
        .for_each(|(a, b)| *a = a.saturating_add(*b));
}

/// BT.709 Y'CbCr plotted as x = Cb, y = Cr with +Cr upward, matching a broadcast vectorscope.
/// Exact integer arithmetic, so `scopes.wgsl` lands every pixel in the same cell.
fn vectorscope_cell(r: u8, g: u8, b: u8) -> (usize, usize) {
    let y = weighted_luma(r, g, b) as i32;
    let scale = LUMA_SCALE as i32;
    let size = VECTORSCOPE_SIZE as i32;
    let half = size / 2;
    let x = (size * (scale * b as i32 - y) + half * CB_DENOM) / CB_DENOM;
    let v = (half * CR_DENOM - size * (scale * r as i32 - y)) / CR_DENOM;
    (x.clamp(0, size - 1) as usize, v.clamp(0, size - 1) as usize)
}

fn encode_layers(counts: &[u32], layers: usize) -> ScopeGrid {
    if layers == 1 {
        return encode_grid(counts, VECTORSCOPE_SIZE, VECTORSCOPE_SIZE, 1);
    }
    let encoded: Vec<(u32, Vec<u8>)> = counts.chunks(VECTORSCOPE_CELLS).map(density).collect();
    ScopeGrid {
        width: VECTORSCOPE_SIZE as u16,
        height: VECTORSCOPE_SIZE as u16,
        channels: layers as u8,
        max_count: encoded[0].0,
        headroom_stops: 0.0,
        data: (0..VECTORSCOPE_CELLS)
            .flat_map(|i| encoded.iter().map(move |(_, data)| data[i]))
            .collect(),
    }
}

fn density(counts: &[u32]) -> (u32, Vec<u8>) {
    let max_count = counts.iter().copied().max().unwrap_or(0);
    let data = match max_count {
        0 => vec![0u8; counts.len()],
        max => {
            let inv = 1.0 / max as f32;
            counts
                .par_iter()
                .map(|&c| ((c as f32 * inv).powf(DENSITY_GAMMA) * 255.0).round() as u8)
                .collect()
        }
    };
    (max_count, data)
}

fn encode_grid(counts: &[u32], width: usize, height: usize, channels: usize) -> ScopeGrid {
    let (max_count, data) = density(counts);
    ScopeGrid {
        width: width as u16,
        height: height as u16,
        channels: channels as u8,
        max_count,
        headroom_stops: 0.0,
        data,
    }
}

#[cfg(test)]
mod tests;
