use rayon::prelude::*;

use crate::edits::{Edits, RetouchMode, RetouchStroke};
use crate::frame::OrientFlips;
use crate::hdr::SourceGain;
use crate::ops::lens_distortion::{LensWarpParams, mask_uv_to_scene_uv};
use crate::ops::retouch::{
    Level, coverage, membrane_fill, point_polyline_distance, stroke_geometry,
};

pub(super) struct EditSpacePlane {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl EditSpacePlane {
    pub(super) fn new(
        gain: &SourceGain,
        orientation: OrientFlips,
        oriented: (u32, u32),
        edits: &Edits,
    ) -> Self {
        let (width, height) = if orientation.0 {
            (gain.height as usize, gain.width as usize)
        } else {
            (gain.width as usize, gain.height as usize)
        };
        let lens = LensWarpParams::from_edits(&edits.lens, oriented.0, oriented.1);
        let mut values = vec![0.0; width * height];
        values
            .par_chunks_mut(width)
            .enumerate()
            .for_each(|(y, row)| {
                let v = (y as f32 + 0.5) / height as f32;
                for (x, out) in row.iter_mut().enumerate() {
                    let scene = mask_uv_to_scene_uv(&lens, [(x as f32 + 0.5) / width as f32, v]);
                    let [u, v] = sensor_uv(orientation, scene);
                    *out = gain.sample(u, v);
                }
            });
        let mut plane = Self {
            width,
            height,
            values,
        };
        for stroke in edits.retouch.iter().filter(|s| s.is_effective()) {
            plane.retouch(stroke);
        }
        plane
    }

    pub(super) fn sample(&self, uv: [f32; 2]) -> f32 {
        self.at_px(
            uv[0].clamp(0.0, 1.0) * self.width as f32 - 0.5,
            uv[1].clamp(0.0, 1.0) * self.height as f32 - 0.5,
        )
    }

    fn at_px(&self, x: f32, y: f32) -> f32 {
        let fx = x.clamp(0.0, (self.width - 1) as f32);
        let fy = y.clamp(0.0, (self.height - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let at = |x: usize, y: usize| self.values[y * self.width + x];
        let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
        let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
        top + (bottom - top) * ty
    }

    fn retouch(&mut self, stroke: &RetouchStroke) {
        let w = self.width;
        let Some(geom) = stroke_geometry(stroke, w, self.height, (false, false, false)) else {
            return;
        };
        let bb = &geom.bbox;
        let (pw, ph) = (bb.x1 - bb.x0, bb.y1 - bb.y0);
        let distance = |x: usize, y: usize| {
            point_polyline_distance(x as f32 + 0.5, y as f32 + 0.5, &geom.points)
        };
        let patch: Vec<f32> = (0..pw * ph)
            .map(|i| {
                let (x, y) = (bb.x0 + i % pw, bb.y0 + i / pw);
                self.at_px(x as f32 + geom.off_x, y as f32 + geom.off_y)
            })
            .collect();
        let residual = matches!(stroke.mode, RetouchMode::Heal).then(|| {
            let known = (0..pw * ph)
                .map(|i| {
                    let (x, y) = (bb.x0 + i % pw, bb.y0 + i / pw);
                    if distance(x, y) < geom.radius_px {
                        [0.0; 4]
                    } else {
                        [self.values[y * w + x] - patch[i], 0.0, 0.0, 1.0]
                    }
                })
                .collect();
            membrane_fill(Level {
                w: pw,
                h: ph,
                px: known,
            })
        });
        for i in 0..pw * ph {
            let (x, y) = (bb.x0 + i % pw, bb.y0 + i / pw);
            let cover = coverage(distance(x, y), geom.radius_px, stroke.hardness) * stroke.opacity;
            if cover <= 0.0 {
                continue;
            }
            let source = patch[i] + residual.as_ref().map_or(0.0, |r| r[i][0]);
            let value = &mut self.values[y * w + x];
            *value += (source - *value) * cover;
        }
    }
}

fn sensor_uv((transposed, flip_h, flip_v): OrientFlips, [u, v]: [f32; 2]) -> [f32; 2] {
    let (mut u, mut v) = if transposed { (v, u) } else { (u, v) };
    if flip_h {
        u = 1.0 - u;
    }
    if flip_v {
        v = 1.0 - v;
    }
    [u, v]
}
