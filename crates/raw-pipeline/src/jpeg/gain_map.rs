mod metadata;
mod mpf;
#[cfg(test)]
mod read;
#[cfg(test)]
mod tests;

use super::segment::{APP1, APP2, segment_bytes};
use crate::PipelineError;
use crate::hdr::GainPlane;
use metadata::GainMapMetadata;

const XMP_SIGNATURE: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

pub type GrayEncoder = fn(&[u8], u32, u32, i32) -> crate::PipelineResult<Vec<u8>>;

pub fn attach(
    primary: &[u8],
    plane: &GainPlane,
    quality: i32,
    gray: GrayEncoder,
) -> crate::PipelineResult<Vec<u8>> {
    let meta = GainMapMetadata::for_plane(plane);
    let gain_map = encode_gain_map(plane, &meta, quality, gray)?;
    let xmp = segment_bytes(
        APP1,
        &[XMP_SIGNATURE, meta.primary_xmp(gain_map.len()).as_bytes()],
    )?;
    let iso = segment_bytes(APP2, &[&metadata::primary_iso()])?;
    let mpf_len = segment_bytes(APP2, &[&mpf::index(0, 0, 0)])?.len();
    let header_end = app_header_end(primary)
        .ok_or_else(|| PipelineError::Encode("gain map: malformed jpeg header".into()))?;
    let header_at = header_end + xmp.len() + iso.len() + mpf::HEADER_OFFSET;
    let primary_len = primary.len() + xmp.len() + iso.len() + mpf_len;
    let mpf = segment_bytes(
        APP2,
        &[&mpf::index(
            to_u32(primary_len)?,
            to_u32(gain_map.len())?,
            to_u32(header_at)?,
        )],
    )?;
    let mut out = Vec::with_capacity(primary_len + gain_map.len());
    insert_after_app_headers(&mut out, primary, &[&xmp, &iso, &mpf])?;
    out.extend_from_slice(&gain_map);
    Ok(out)
}

fn encode_gain_map(
    plane: &GainPlane,
    meta: &GainMapMetadata,
    quality: i32,
    gray: GrayEncoder,
) -> crate::PipelineResult<Vec<u8>> {
    let jpeg = gray(&meta.quantize(plane), plane.width, plane.height, quality)?;
    let xmp = segment_bytes(APP1, &[XMP_SIGNATURE, meta.gain_map_xmp().as_bytes()])?;
    let iso = segment_bytes(APP2, &[&meta.gain_map_iso()])?;
    let mut out = Vec::with_capacity(jpeg.len() + xmp.len() + iso.len());
    insert_after_app_headers(&mut out, &jpeg, &[&xmp, &iso])?;
    Ok(out)
}

fn insert_after_app_headers(
    out: &mut Vec<u8>,
    jpeg: &[u8],
    segments: &[&[u8]],
) -> crate::PipelineResult<()> {
    let at = app_header_end(jpeg)
        .ok_or_else(|| PipelineError::Encode("gain map: malformed jpeg header".into()))?;
    out.extend_from_slice(&jpeg[..at]);
    segments.iter().for_each(|s| out.extend_from_slice(s));
    out.extend_from_slice(&jpeg[at..]);
    Ok(())
}

fn app_header_end(jpeg: &[u8]) -> Option<usize> {
    if jpeg.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut at = 2;
    while let [0xFF, 0xE0 | 0xE1, hi, lo, ..] = *jpeg.get(at..)? {
        at += 2 + u16::from_be_bytes([hi, lo]) as usize;
    }
    (at <= jpeg.len()).then_some(at)
}

fn to_u32(len: usize) -> crate::PipelineResult<u32> {
    u32::try_from(len).map_err(|_| PipelineError::Encode("gain map: file over 4 GiB".into()))
}
