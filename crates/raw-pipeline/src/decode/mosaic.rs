use crate::sensor_sample::cfa_block;
use rawler::RawImage;
use rawler::imgop::{Point, Rect};
use rayon::prelude::*;

pub(crate) fn active_area(raw: &RawImage) -> Rect {
    raw.active_area
        .unwrap_or_else(|| Rect::new(Point::zero(), raw.dim()))
}

pub(crate) struct Cfa {
    dim: usize,
    table: Vec<usize>,
}

impl Cfa {
    pub(crate) fn new(pattern: &str) -> Self {
        let (dim, table) = cfa_block(pattern);
        Self { dim, table }
    }

    pub(crate) fn dim(&self) -> usize {
        self.dim
    }

    pub(crate) fn color(&self, x: usize, y: usize) -> usize {
        self.table[(y % self.dim) * self.dim + x % self.dim]
    }
}

pub(crate) struct Mosaic<'a> {
    data: &'a mut [f32],
    pub width: usize,
    pub height: usize,
    pub cfa: Cfa,
}

impl<'a> Mosaic<'a> {
    pub(crate) fn new(data: &'a mut [f32], width: usize, height: usize, pattern: &str) -> Self {
        Self {
            data,
            width,
            height,
            cfa: Cfa::new(pattern),
        }
    }

    pub(crate) fn get(&self, x: usize, y: usize) -> f32 {
        self.data[y * self.width + x]
    }

    pub(crate) fn set(&mut self, x: usize, y: usize, value: f32) {
        self.data[y * self.width + x] = value;
    }

    pub(crate) fn par_rows_mut(
        &mut self,
    ) -> (
        impl IndexedParallelIterator<Item = (usize, &mut [f32])> + '_,
        &Cfa,
    ) {
        let rows = self.data.par_chunks_mut(self.width.max(1)).enumerate();
        (rows, &self.cfa)
    }
}
