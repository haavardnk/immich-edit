use std::sync::Arc;

use half::f16;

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
}
