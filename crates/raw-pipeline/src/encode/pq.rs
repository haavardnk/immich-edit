use rayon::prelude::*;

use crate::PipelineError;
use crate::color::mat3_vec;
use crate::frame::{OutputColorSpace, OutputFormat};
use crate::hdr::GainPlane;
use crate::metadata::exif::ExifBlock;

pub const SDR_WHITE_NITS: f32 = 203.0;
const PQ_PEAK_NITS: f32 = 10_000.0;
const M1: f32 = 2610.0 / 16384.0;
const M2: f32 = 2523.0 / 4096.0 * 128.0;
const C1: f32 = 3424.0 / 4096.0;
const C2: f32 = 2413.0 / 4096.0 * 32.0;
const C3: f32 = 2392.0 / 4096.0 * 32.0;

const SRGB_LINEAR_TO_REC2020: [[f32; 3]; 3] = [
    [0.627_403_9, 0.329_283_04, 0.043_313_07],
    [0.069_097_29, 0.919_540_4, 0.011_362_316],
    [0.016_391_44, 0.088_013_31, 0.895_595_25],
];

pub fn pq_encode(nits: f32) -> f32 {
    let y = (nits / PQ_PEAK_NITS).clamp(0.0, 1.0).powf(M1);
    ((C1 + C2 * y) / (1.0 + C3 * y)).powf(M2)
}

pub fn pq_decode(signal: f32) -> f32 {
    let e = signal.clamp(0.0, 1.0).powf(1.0 / M2);
    let y = ((e - C1).max(0.0) / (C2 - C3 * e)).powf(1.0 / M1);
    y * PQ_PEAK_NITS
}

pub fn pq_rec2020(rgb16: &[u16], gain: &GainPlane, space: OutputColorSpace) -> Vec<u16> {
    let transfer = space.spec().transfer;
    let linear: Vec<f32> = (0..=u16::MAX)
        .map(|v| transfer.to_linear(f32::from(v) / 65535.0))
        .collect();
    let mut out = vec![0u16; rgb16.len()];
    out.par_chunks_mut(3)
        .zip(rgb16.par_chunks(3))
        .zip(gain.log2.par_iter())
        .for_each(|((dst, src), log2)| {
            let scale = log2.to_f32().exp2() * SDR_WHITE_NITS;
            let rgb = space.to_srgb_linear([0, 1, 2].map(|c| linear[usize::from(src[c])]));
            let wide = mat3_vec(&SRGB_LINEAR_TO_REC2020, rgb);
            dst.iter_mut().zip(wide).for_each(|(d, v)| {
                *d = (pq_encode(v.max(0.0) * scale) * 65535.0).round() as u16;
            });
        });
    out
}

fn peak_nits(gain: &GainPlane) -> f32 {
    (SDR_WHITE_NITS * gain.peak_log2().exp2()).min(PQ_PEAK_NITS)
}

pub fn encode_pq(
    rgb16: &[u16],
    (width, height): (u32, u32),
    format: &OutputFormat,
    space: OutputColorSpace,
    exif: Option<&ExifBlock>,
    gain: &GainPlane,
) -> crate::PipelineResult<Vec<u8>> {
    if (gain.width, gain.height) != (width, height) {
        return Err(PipelineError::Encode(format!(
            "pq: {}x{} gain for a {width}x{height} image",
            gain.width, gain.height
        )));
    }
    let pq = pq_rec2020(rgb16, gain, space);
    match *format {
        OutputFormat::Avif { quality } => super::encode_avif_pq(&pq, width, height, quality, exif),
        OutputFormat::Heic { quality } => super::encode_heic_pq(&pq, width, height, quality, exif),
        OutputFormat::Jxl { .. } => super::encode_jxl_pq(&pq, width, height, peak_nits(gain), exif),
        _ => Err(PipelineError::Encode(format!(
            "pq: {format:?} cannot carry pq"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use half::f16;

    use super::*;

    fn flat(width: u32, height: u32, log2: f32) -> GainPlane {
        GainPlane {
            width,
            height,
            log2: vec![f16::from_f32(log2); (width * height) as usize],
            headroom_stops: 4.0,
        }
    }

    #[test]
    fn pq_round_trips_and_pins_reference_white() {
        for nits in [0.1, 1.0, 100.0, SDR_WHITE_NITS, 1000.0, 4000.0] {
            let back = pq_decode(pq_encode(nits));
            assert!((back - nits).abs() <= nits * 1e-4, "{nits} -> {back}");
        }
        assert!((pq_encode(SDR_WHITE_NITS) - 0.5806).abs() < 1e-3);
        assert!((pq_encode(PQ_PEAK_NITS) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sdr_white_lands_at_203_nits_and_the_gain_lifts_it() {
        for space in OutputColorSpace::ALL {
            for (log2, nits) in [(0.0, SDR_WHITE_NITS), (2.0, 4.0 * SDR_WHITE_NITS)] {
                let out = pq_rec2020(&[u16::MAX; 3], &flat(1, 1, log2), space);
                for v in out {
                    let got = pq_decode(f32::from(v) / 65535.0);
                    assert!((got - nits).abs() <= nits * 0.01, "{space:?} {log2}: {got}");
                }
            }
        }
    }

    #[test]
    fn srgb_primaries_sit_inside_rec2020() {
        let red = pq_rec2020(&[u16::MAX, 0, 0], &flat(1, 1, 0.0), OutputColorSpace::SRgb);
        assert!(red[0] > red[1] && red[1] > 0 && red[2] > 0, "{red:?}");
    }
}
