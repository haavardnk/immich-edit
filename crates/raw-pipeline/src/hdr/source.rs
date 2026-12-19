use std::sync::Arc;

use half::f16;

use crate::frame::OrientFlips;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceHdrKind {
    GainMap,
    Pq,
    Hlg,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct SourceHdrInfo {
    pub kind: SourceHdrKind,
    pub headroom_stops: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceGain {
    pub width: u32,
    pub height: u32,
    pub log2: Vec<f16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceHdr {
    pub kind: SourceHdrKind,
    pub headroom_stops: f32,
    pub gain: Option<Arc<SourceGain>>,
}

impl SourceGain {
    pub fn bytes(&self) -> u64 {
        (self.log2.len() * size_of::<f16>()) as u64
    }

    pub fn sample(&self, u: f32, v: f32) -> f32 {
        let w = self.width as usize;
        let h = self.height as usize;
        let fx = (u.clamp(0.0, 1.0) * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let fy = (v.clamp(0.0, 1.0) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let x0 = fx as usize;
        let y0 = fy as usize;
        let x1 = (x0 + 1).min(w - 1);
        let y1 = (y0 + 1).min(h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let at = |x: usize, y: usize| self.log2[y * w + x].to_f32();
        let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
        let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
        top + (bottom - top) * ty
    }
    pub fn oriented(&self, orientation: OrientFlips) -> Self {
        let (width, height) = if orientation.0 {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        let (sw, sh) = (self.width as usize, self.height as usize);
        let log2 = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let uv = [
                    (x as f32 + 0.5) / width as f32,
                    (y as f32 + 0.5) / height as f32,
                ];
                let [u, v] = sensor_uv(orientation, uv);
                let sx = ((u * sw as f32) as usize).min(sw - 1);
                let sy = ((v * sh as f32) as usize).min(sh - 1);
                self.log2[sy * sw + sx]
            })
            .collect();
        Self {
            width,
            height,
            log2,
        }
    }

    pub fn within(&self, long_edge: u32) -> Self {
        let mut gain = self.clone();
        while gain.width.max(gain.height) > long_edge.max(1) && gain.width.min(gain.height) > 1 {
            gain = gain.halved();
        }
        gain
    }

    fn halved(&self) -> Self {
        let (sw, sh) = (self.width as usize, self.height as usize);
        let (width, height) = (sw.div_ceil(2), sh.div_ceil(2));
        let at = |x: usize, y: usize| self.log2[y.min(sh - 1) * sw + x.min(sw - 1)].to_f32();
        let log2 = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (x, y) = (2 * x, 2 * y);
                f16::from_f32((at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0)
            })
            .collect();
        Self {
            width: width as u32,
            height: height as u32,
            log2,
        }
    }
}

pub(crate) fn sensor_uv((transposed, flip_h, flip_v): OrientFlips, [u, v]: [f32; 2]) -> [f32; 2] {
    let (mut u, mut v) = if transposed { (v, u) } else { (u, v) };
    if flip_h {
        u = 1.0 - u;
    }
    if flip_v {
        v = 1.0 - v;
    }
    [u, v]
}

impl SourceHdr {
    pub fn is_scene_linear(&self) -> bool {
        matches!(self.kind, SourceHdrKind::Pq | SourceHdrKind::Hlg)
    }

    pub fn info(&self) -> SourceHdrInfo {
        SourceHdrInfo {
            kind: self.kind,
            headroom_stops: self.headroom_stops,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.gain.as_ref().map_or(0, |gain| gain.bytes())
    }

    pub fn oriented(&self, orientation: OrientFlips) -> Self {
        Self {
            gain: self
                .gain
                .as_ref()
                .map(|gain| Arc::new(gain.oriented(orientation))),
            ..self.clone()
        }
    }
}
