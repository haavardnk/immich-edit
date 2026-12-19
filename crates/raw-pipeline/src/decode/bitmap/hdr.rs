mod apple;
#[cfg(fuzzing)]
mod fuzz;
pub(super) mod heif;
mod heif_items;
mod jpeg;
pub(super) mod jxl;
mod orient;
mod params;
mod plane;
mod probe;
mod transfer;

use std::sync::Arc;

use rayon::prelude::*;

use crate::hdr::{SourceHdr, SourceHdrKind};
#[cfg(fuzzing)]
pub use fuzz::fuzz_hdr_metadata;
pub(super) use plane::SdrBase;
pub use probe::{HdrProbe, probe_hdr};
pub(super) use transfer::HdrEncoding;

pub(super) fn from_jpeg(data: &[u8], base: &SdrBase) -> Option<SourceHdr> {
    let (params, image) = jpeg::gain_map(data, (base.width, base.height))?;
    Some(SourceHdr {
        kind: SourceHdrKind::GainMap,
        headroom_stops: params.headroom_stops(),
        gain: Some(Arc::new(plane::source_gain(&params, &image, base))),
    })
}

pub(super) fn linear(encoding: HdrEncoding, signal: &[f32]) -> (Vec<f32>, SourceHdr) {
    let mut rgb = vec![0.0f32; signal.len()];
    rgb.par_chunks_mut(3)
        .zip(signal.par_chunks(3))
        .for_each(|(dst, src)| dst.copy_from_slice(&encoding.to_linear([src[0], src[1], src[2]])));
    let peak = rgb.par_iter().copied().reduce(|| 0.0, f32::max);
    let hdr = SourceHdr {
        kind: encoding.kind(),
        headroom_stops: peak.max(1.0).log2(),
        gain: None,
    };
    (rgb, hdr)
}
