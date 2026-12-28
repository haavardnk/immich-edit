use half::f16;

use crate::color::srgb_lin_to_prophoto_matrix;
use crate::dcp::{HueSatMap, ToneCurve};
use crate::edits::Edits;
use crate::frame::{FrameMeta, PreviewMode, RenderOptions};
use crate::ops::ResolvedDcp;

#[cfg(any(feature = "web", test))]
pub mod browser;
#[cfg(feature = "native")]
mod cpu;
pub(crate) mod display;
mod follow;
pub mod range;
pub(crate) mod source;
#[cfg(test)]
mod tests;

#[cfg(feature = "native")]
pub(crate) use cpu::GAIN_TEXEL_BYTES;
pub use source::{SourceGain, SourceHdr, SourceHdrInfo, SourceHdrKind};

const CLIP_REFERENCE_STOPS: f32 = 1.0;
const CLIP_MARGIN_STOPS: f32 = 0.5;
const KNEE_FLOOR: f32 = 0.18;
const SLOPE_STEPS: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GainCurve {
    knee: f32,
    knee_log2: f32,
    knee_y: f32,
    depth: f32,
    alpha: f32,
    beta: f32,
}

impl GainCurve {
    fn new(headroom_stops: f32, clip_stops: f32, tone: Option<&ToneCurve>) -> Self {
        let (knee, slope) = match tone {
            Some(curve) => profile_knee(curve),
            None => (1.0, 1.0),
        };
        let knee_log2 = knee.log2();
        let knee_y = sdr_tone(tone, knee).max(f32::MIN_POSITIVE).log2();
        let depth = headroom_stops - knee_y;
        let alpha = slope / depth;
        let reach = clip_stops - knee_log2;
        let exponent = (depth / CLIP_MARGIN_STOPS).ln();
        let beta = ((exponent - alpha * reach) / (reach * reach)).max(0.0);
        Self {
            knee,
            knee_log2,
            knee_y,
            depth,
            alpha,
            beta,
        }
    }

    pub(crate) fn uniform(&self) -> [[f32; 4]; 2] {
        [
            [self.knee, self.knee_log2, self.knee_y, self.depth],
            [self.alpha, self.beta, 0.0, 0.0],
        ]
    }
}

fn sdr_tone(tone: Option<&ToneCurve>, m: f32) -> f32 {
    let clipped = m.min(1.0);
    tone.map_or(clipped, |curve| curve.eval(clipped))
}

fn log_slope(curve: &ToneCurve, m: f32, step: f32) -> f32 {
    let lo = m - step;
    let hi = m + step;
    let rise =
        curve.eval(hi).max(f32::MIN_POSITIVE).log2() - curve.eval(lo).max(f32::MIN_POSITIVE).log2();
    rise / (hi.log2() - lo.log2())
}

fn profile_knee(curve: &ToneCurve) -> (f32, f32) {
    let step = 1.0 / SLOPE_STEPS as f32;
    (1..SLOPE_STEPS)
        .rev()
        .map(|i| i as f32 * step)
        .take_while(|m| *m >= KNEE_FLOOR)
        .map(|m| (m, log_slope(curve, m, step)))
        .find(|(_, slope)| *slope >= 1.0)
        .unwrap_or_else(|| (KNEE_FLOOR, log_slope(curve, KNEE_FLOOR, step)))
}

pub fn wants_gain(edits: &Edits, opts: &RenderOptions, source: Option<&SourceHdr>) -> bool {
    opts.hdr
        && edits.hdr.resolve(source.map(SourceHdr::info)).enabled
        && matches!(opts.preview_mode, PreviewMode::None)
}

pub(crate) fn headroom_stops(edits: &Edits, source: Option<&SourceHdr>) -> f32 {
    edits
        .hdr
        .resolve(source.map(SourceHdr::info))
        .headroom_stops as f32
}

fn clip_stops(edits: &Edits, meta: &FrameMeta) -> f32 {
    let scene = meta
        .source_hdr
        .as_ref()
        .filter(|s| s.is_scene_linear())
        .map_or(CLIP_REFERENCE_STOPS, |s| {
            s.headroom_stops.max(CLIP_REFERENCE_STOPS)
        });
    scene + (meta.baseline_ev.max(0.0) + edits.basic.exposure_ev as f32).max(0.0)
}

pub(crate) struct HdrGain<'a> {
    pub(crate) curve: GainCurve,
    pub(crate) look: Option<&'a HueSatMap>,
    pub(crate) tone: Option<&'a ToneCurve>,
    pub(crate) to_pp: [[f32; 3]; 3],
}

impl<'a> HdrGain<'a> {
    pub(crate) fn for_render(
        edits: &Edits,
        opts: &RenderOptions,
        dcp: Option<&'a ResolvedDcp>,
        meta: &FrameMeta,
    ) -> Option<Self> {
        let source = meta.source_hdr.as_ref();
        if !wants_gain(edits, opts, source) {
            return None;
        }
        let tone = dcp.and_then(|d| d.tone_curve.as_deref());
        Some(Self {
            curve: GainCurve::new(headroom_stops(edits, source), clip_stops(edits, meta), tone),
            look: dcp.and_then(|d| d.look_table.as_deref()),
            tone,
            to_pp: dcp.map_or_else(srgb_lin_to_prophoto_matrix, |d| d.to_pp),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainPlane {
    pub width: u32,
    pub height: u32,
    pub log2: Vec<f16>,
    pub headroom_stops: f32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HdrHistogram {
    pub bins: Vec<u32>,
    pub headroom_stops: f32,
}

impl GainPlane {
    pub(crate) fn followed(
        log2: Vec<f16>,
        (width, height): (u32, u32),
        meta: &FrameMeta,
        edits: &Edits,
    ) -> Self {
        let mut plane = Self {
            width,
            height,
            log2,
            headroom_stops: headroom_stops(edits, meta.source_hdr.as_ref()),
        };
        follow::follow_source(&mut plane, meta, edits);
        plane
    }

    pub fn peak_log2(&self) -> f32 {
        self.log2
            .iter()
            .map(|v| v.to_f32())
            .filter(|v| v.is_finite())
            .fold(0.0f32, f32::max)
    }
}
