use half::f16;
use rayon::prelude::*;

use super::{GainCurve, HdrGain, sdr_tone};
use crate::color::dcp_scene_pp;

pub(crate) const GAIN_TEXEL_BYTES: u64 = 2;
const CHUNK: usize = 4096;

impl GainCurve {
    pub(super) fn hdr_log2(&self, m: f32) -> f32 {
        let d = m.log2() - self.knee_log2;
        self.knee_y + self.depth * (1.0 - (-(self.alpha * d + self.beta * d * d)).exp())
    }

    pub(super) fn log2_gain(&self, m: f32, sdr: f32) -> f32 {
        if m <= self.knee || m.is_nan() {
            return 0.0;
        }
        (self.hdr_log2(m) - sdr.log2()).max(0.0)
    }
}

impl HdrGain<'_> {
    fn log2_at(&self, rgb: [f32; 3]) -> f32 {
        let pp = dcp_scene_pp(self.look, &self.to_pp, rgb);
        let m = pp[0].max(pp[1]).max(pp[2]);
        self.curve.log2_gain(m, sdr_tone(self.tone, m))
    }

    pub(crate) fn log2_plane(&self, linear: &[f32]) -> Vec<f16> {
        let mut log2 = vec![f16::ZERO; linear.len() / 3];
        log2.par_chunks_mut(CHUNK)
            .zip(linear.par_chunks(3 * CHUNK))
            .for_each(|(dst, src)| {
                for (out, px) in dst.iter_mut().zip(src.as_chunks::<3>().0) {
                    *out = f16::from_f32(self.log2_at(*px));
                }
            });
        log2
    }
}
