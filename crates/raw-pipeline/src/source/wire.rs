use std::borrow::Cow;
use std::io::Read;
#[cfg(feature = "native")]
use std::io::Write;
use std::sync::Arc;

use half::f16;

#[cfg(feature = "native")]
use rayon::prelude::*;

#[cfg(feature = "native")]
use super::SourceCoding;
use super::{SourceImage, header};
use crate::hdr::SourceGain;
use crate::{PipelineError, PipelineResult};

const MAGIC: &[u8; 4] = b"IESR";
const PLAIN_MAGIC: &[u8; 4] = b"IESP";
const VERSION: u32 = 5;
const OLDEST_VERSION: u32 = 3;
pub(super) const HDR_SINCE: u32 = 4;
pub(super) const BASELINE_SINCE: u32 = 5;
const PREFIX_BYTES: usize = 12;
const MAX_HEADER_BYTES: usize = 4096;
pub(crate) const MAX_PIXELS: u64 = 128 * 1024 * 1024;
#[cfg(feature = "native")]
const ZSTD_LEVEL: i32 = 1;

pub(crate) fn wire_pixels(width: u64, height: u64) -> Option<usize> {
    let pixels = width.checked_mul(height)?;
    (pixels > 0 && pixels <= MAX_PIXELS).then_some(pixels as usize)
}

#[cfg(feature = "native")]
pub fn encode(image: &SourceImage, coding: SourceCoding) -> PipelineResult<Vec<u8>> {
    let (w, h) = image.header.dims;
    let Some(pixels) = wire_pixels(w.into(), h.into()) else {
        return Err(PipelineError::Encode(format!(
            "source dims {w}x{h} out of range"
        )));
    };
    if image.rgb_f16.len() != pixels * 3 {
        return Err(PipelineError::Encode(format!(
            "source holds {} samples, expected {w}x{h}x3",
            image.rgb_f16.len()
        )));
    }
    let context = image.header.context.map_or(0, |c| c.samples());
    if image.context.len() as u64 != context {
        return Err(PipelineError::Encode(format!(
            "source context holds {} samples, expected {context}",
            image.context.len()
        )));
    }
    let full = image.header.window.map_or(image.header.dims, |w| w.full);
    let gain = image
        .header
        .meta
        .source_hdr
        .as_ref()
        .and_then(|source| source.gain.as_deref())
        .map(|gain| gain.within(full.0.max(full.1)));
    let mut head = Vec::new();
    header::write(&image.header, gain.as_ref(), &mut head)?;
    let planes = to_planes(&image.rgb_f16, w as usize, h as usize);
    let grids: Vec<u8> = image.context.iter().flat_map(|v| v.to_le_bytes()).collect();
    let gains: Vec<u8> = gain
        .iter()
        .flat_map(|g| g.log2.iter().flat_map(|v| v.to_bits().to_le_bytes()))
        .collect();
    match coding {
        SourceCoding::Framed => Ok(assemble(
            MAGIC,
            &head,
            &compress(&[&planes, &grids, &gains])?,
        )),
        SourceCoding::ZstdContent => compress(&[
            &prefix(PLAIN_MAGIC, head.len()),
            &head,
            &planes,
            &grids,
            &gains,
        ]),
    }
}

#[cfg(feature = "native")]
fn compress(parts: &[&[u8]]) -> PipelineResult<Vec<u8>> {
    let encode_err = |e: std::io::Error| PipelineError::Encode(format!("source payload: {e}"));
    let mut encoder = zstd::stream::Encoder::new(Vec::new(), ZSTD_LEVEL).map_err(encode_err)?;
    encoder
        .multithread(rayon::current_num_threads() as u32)
        .map_err(encode_err)?;
    for part in parts {
        encoder.write_all(part).map_err(encode_err)?;
    }
    encoder.finish().map_err(encode_err)
}

#[cfg(feature = "native")]
fn prefix(magic: &[u8; 4], head_len: usize) -> [u8; PREFIX_BYTES] {
    let mut out = [0u8; PREFIX_BYTES];
    out[..4].copy_from_slice(magic);
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out[8..].copy_from_slice(&(head_len as u32).to_le_bytes());
    out
}

#[cfg(feature = "native")]
fn assemble(magic: &[u8; 4], head: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PREFIX_BYTES + head.len() + payload.len());
    out.extend_from_slice(&prefix(magic, head.len()));
    out.extend_from_slice(head);
    out.extend_from_slice(payload);
    out
}

pub fn decode(bytes: &[u8]) -> PipelineResult<SourceImage> {
    let invalid = |why: &str| PipelineError::Decode(format!("source: {why}"));
    if bytes.len() < PREFIX_BYTES {
        return Err(invalid("not a source stream"));
    }
    let compressed = match &bytes[..4] {
        magic if magic == MAGIC => true,
        magic if magic == PLAIN_MAGIC => false,
        _ => return Err(invalid("not a source stream")),
    };
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if !(OLDEST_VERSION..=VERSION).contains(&version) {
        return Err(invalid(&format!("unsupported version {version}")));
    }
    let head_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if head_len > MAX_HEADER_BYTES || head_len > bytes.len() - PREFIX_BYTES {
        return Err(invalid("header length out of range"));
    }
    let (head, payload) = bytes[PREFIX_BYTES..].split_at(head_len);
    let mut header = header::read(head, version)?;
    let (w, h) = header.dims;
    let Some(pixels) = wire_pixels(w.into(), h.into()) else {
        return Err(invalid(&format!("dims {w}x{h} out of range")));
    };
    let expected = pixels * 6;
    let context = header.context.map_or(0, |c| c.samples());
    if context > MAX_PIXELS {
        return Err(invalid(&format!(
            "context of {context} samples out of range"
        )));
    }
    let gain_samples = header
        .meta
        .source_hdr
        .as_ref()
        .and_then(|source| source.gain.as_deref())
        .map_or(0, |gain| gain.width as usize * gain.height as usize);
    let grid_bytes = context as usize * 4;
    let payload_len = expected + grid_bytes + gain_samples * 2;
    let payload = if compressed {
        let mut plain = Vec::with_capacity(payload_len);
        ruzstd::decoding::StreamingDecoder::new(payload)
            .map_err(|e| invalid(&format!("payload: {e}")))?
            .take(payload_len as u64 + 1)
            .read_to_end(&mut plain)
            .map_err(|e| invalid(&format!("payload: {e}")))?;
        Cow::Owned(plain)
    } else {
        Cow::Borrowed(payload)
    };
    if payload.len() != payload_len {
        return Err(invalid("payload size does not match dims"));
    }
    let (planes, rest) = payload.split_at(expected);
    let (grids, gains) = rest.split_at(grid_bytes);
    if let Some(gain) = header
        .meta
        .source_hdr
        .as_mut()
        .and_then(|source| source.gain.as_mut())
    {
        let log2: Vec<f16> = gains
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f16::from_le_bytes(*b))
            .collect();
        if log2.iter().any(|v| !v.is_finite()) {
            return Err(invalid("hdr gain is not finite"));
        }
        *gain = Arc::new(SourceGain {
            width: gain.width,
            height: gain.height,
            log2,
        });
    }
    Ok(SourceImage {
        header,
        rgb_f16: from_planes(planes, w as usize, h as usize),
        context: grids
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect(),
    })
}

#[cfg(feature = "native")]
pub(crate) fn to_planes(rgb: &[u16], w: usize, h: usize) -> Vec<u8> {
    let samples = w * h * 3;
    let mut planes = vec![0u8; samples * 2];
    let (hi, lo) = planes.split_at_mut(samples);
    hi.par_chunks_mut(w.max(1))
        .zip(lo.par_chunks_mut(w.max(1)))
        .enumerate()
        .for_each(|(i, (hi_row, lo_row))| {
            let c = i / h;
            let y = i % h;
            let row = &rgb[y * w * 3..(y + 1) * w * 3];
            let mut prev = 0u16;
            for ((px, high), low) in row.as_chunks::<3>().0.iter().zip(hi_row).zip(lo_row) {
                [*high, *low] = px[c].wrapping_sub(prev).to_be_bytes();
                prev = px[c];
            }
        });
    planes
}

pub(crate) fn from_planes(planes: &[u8], w: usize, h: usize) -> Vec<u16> {
    let samples = w * h * 3;
    let (hi, lo) = planes.split_at(samples);
    let mut rgb = vec![0u16; samples];
    for (y, row) in rgb.chunks_exact_mut(w * 3).enumerate() {
        let rows: [(&[u8], &[u8]); 3] = std::array::from_fn(|c| {
            let start = (c * h + y) * w;
            (&hi[start..start + w], &lo[start..start + w])
        });
        let mut prev = [0u16; 3];
        for (x, px) in row.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            prev = std::array::from_fn(|c| {
                prev[c].wrapping_add(u16::from_be_bytes([rows[c].0[x], rows[c].1[x]]))
            });
            px.copy_from_slice(&prev);
        }
    }
    rgb
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::*;
    use crate::frame::FrameMeta;
    use crate::source::{
        ContextGrid, ContextPart, LinearKind, SourceContext, SourceHeader, SourceWindow,
    };

    fn context() -> SourceContext {
        let mut context = SourceContext::default();
        context.set(
            ContextPart::Haze,
            ContextGrid {
                level: 2,
                origin: (30, 60),
                dims: (12, 5),
            },
        );
        context.set(
            ContextPart::Shadows,
            ContextGrid {
                level: 5,
                origin: (3, 7),
                dims: (4, 3),
            },
        );
        context
    }

    fn image(w: u32, h: u32) -> SourceImage {
        let context = context();
        SourceImage {
            header: SourceHeader {
                meta: FrameMeta {
                    width: 6000,
                    height: 4000,
                    wb_coeffs: [2.0, 1.0, 1.5, f32::NAN],
                    xyz_to_cam: [[0.5; 3], [0.25; 3], [-0.125; 3], [f32::NAN; 3]],
                    color_matrices: vec![(2856.0, [[0.75; 3]; 4]), (6504.0, [[0.25; 3]; 4])],
                    orientation: (true, false, true),
                    is_raw: true,
                    capture_sigma: Some(0.7),
                    baseline_ev: -0.75,
                    model: "Camera Ø".into(),
                    source_hdr: None,
                },
                kind: LinearKind::PostWb,
                dims: (w, h),
                atmosphere: Some([0.9, 0.8, 0.7]),
                window: Some(SourceWindow {
                    origin: (128, 256),
                    full: (6000, 4000),
                }),
                context: Some(context),
            },
            rgb_f16: (0..w * h * 3)
                .map(|i| half::f16::from_f32((i as f32 * 0.37).sin() * 4.0).to_bits())
                .collect(),
            context: (0..context.samples())
                .map(|i| (i as f32 * 0.11).cos())
                .collect(),
        }
    }

    #[test]
    fn a_source_round_trips_bit_for_bit() {
        let original = image(37, 11);
        let bytes = encode(&original, SourceCoding::Framed).unwrap();
        let decoded = decode(&bytes).unwrap();
        if decoded.rgb_f16 != original.rgb_f16
            || decoded.header.context != original.header.context
            || decoded
                .context
                .iter()
                .map(|v| v.to_bits())
                .ne(original.context.iter().map(|v| v.to_bits()))
            || encode(&decoded, SourceCoding::Framed).unwrap() != bytes
        {
            panic!("source changed across the wire");
        }
        assert_eq!(decoded.header.meta.baseline_ev, -0.75);
        if !decoded.header.meta.xyz_to_cam[3][0].is_nan() {
            panic!("a NaN matrix entry did not survive the wire");
        }
    }

    #[test]
    fn sources_from_before_a_header_field_still_decode() {
        let original = image(37, 11);
        let current = encode(&original, SourceCoding::Framed).unwrap();
        let model = "Camera Ø".as_bytes();
        let model_at = current
            .windows(model.len())
            .position(|w| w == model)
            .unwrap();
        let older = |version: u32, has_hdr: bool| {
            let mut bytes = current.clone();
            let hdr_at = model_at + model.len();
            if !has_hdr {
                assert_eq!(bytes.remove(hdr_at), 0);
            }
            bytes.drain(model_at - 1 - size_of::<f32>()..model_at - 1);
            let removed = (current.len() - bytes.len()) as u32;
            let head_len = u32::from_le_bytes(current[8..12].try_into().unwrap()) - removed;
            bytes[4..8].copy_from_slice(&version.to_le_bytes());
            bytes[8..12].copy_from_slice(&head_len.to_le_bytes());
            decode(&bytes)
        };
        for (version, has_hdr) in [(4, true), (3, false)] {
            let decoded = older(version, has_hdr).unwrap();
            assert_eq!(decoded.rgb_f16, original.rgb_f16);
            assert_eq!(decoded.header.meta.baseline_ev, 0.0);
            assert!(decoded.header.meta.source_hdr.is_none());
        }
        assert!(older(2, false).is_err());
    }

    #[test]
    fn a_source_with_an_absurd_baseline_exposure_is_refused() {
        for baseline_ev in [-150.0, 6.0, f32::NAN] {
            let mut image = image(8, 8);
            image.header.meta.baseline_ev = baseline_ev;
            assert!(decode(&encode(&image, SourceCoding::Framed).unwrap()).is_err());
        }
    }

    fn gain_source(gain: crate::hdr::SourceGain) -> SourceImage {
        let mut image = image(37, 11);
        image.header.meta.source_hdr = Some(crate::hdr::SourceHdr {
            kind: crate::hdr::SourceHdrKind::GainMap,
            headroom_stops: 2.6,
            gain: Some(std::sync::Arc::new(gain)),
        });
        image
    }

    fn ramp_gain(width: u32, height: u32) -> crate::hdr::SourceGain {
        crate::hdr::SourceGain {
            width,
            height,
            log2: (0..width * height)
                .map(|i| half::f16::from_f32(i as f32 / 64.0))
                .collect(),
        }
    }

    #[test]
    fn an_hdr_source_crosses_the_wire_with_its_gain() {
        let original = gain_source(ramp_gain(9, 4));
        for coding in [SourceCoding::Framed, SourceCoding::ZstdContent] {
            let body = encode(&original, coding).unwrap();
            let bytes = match coding {
                SourceCoding::Framed => body,
                SourceCoding::ZstdContent => zstd::decode_all(body.as_slice()).unwrap(),
            };
            let decoded = decode(&bytes).unwrap();
            if decoded.header.meta.source_hdr != original.header.meta.source_hdr
                || decoded.rgb_f16 != original.rgb_f16
            {
                panic!("an hdr source changed across the wire ({coding:?})");
            }
        }
    }

    #[test]
    fn a_gain_larger_than_the_source_is_halved_until_it_fits() {
        let mut original = gain_source(ramp_gain(150, 60));
        original.header.window = None;
        original.header.context = None;
        original.context.clear();
        let bytes = encode(&original, SourceCoding::Framed).unwrap();
        let source = decode(&bytes).unwrap().header.meta.source_hdr.unwrap();
        let gain = source.gain.unwrap();
        if (gain.width, gain.height) != (19, 8) || gain.log2[0] != half::f16::from_f32(528.5 / 64.0)
        {
            panic!(
                "gain reached the wire as {}x{}, first {}",
                gain.width, gain.height, gain.log2[0]
            );
        }
    }

    #[test]
    fn a_gain_that_is_not_finite_is_rejected() {
        let mut gain = ramp_gain(4, 4);
        gain.log2[5] = half::f16::NAN;
        let bytes = encode(&gain_source(gain), SourceCoding::Framed).unwrap();
        if decode(&bytes).is_ok() {
            panic!("a NaN gain decoded");
        }
    }

    #[test]
    fn zstd_content_decodes_to_the_same_source_within_the_http_window() {
        let original = image(256, 128);
        let body = encode(&original, SourceCoding::ZstdContent).unwrap();
        let descriptor = body[4];
        if descriptor & 0x20 != 0 {
            panic!("single-segment frame: the window equals the content size");
        }
        let exponent = u32::from(body[5] >> 3);
        let base = 1u64 << (10 + exponent);
        let window = base + base / 8 * u64::from(body[5] & 7);
        if window > 8 << 20 {
            panic!("{window} byte window exceeds the 8 MiB HTTP zstd limit (RFC 9659)");
        }
        let mut plain = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(body.as_slice())
            .unwrap()
            .read_to_end(&mut plain)
            .unwrap();
        let decoded = decode(&plain).unwrap();
        if decoded.rgb_f16 != original.rgb_f16
            || decoded.header.dims != original.header.dims
            || decoded.context != original.context
        {
            panic!("zstd content changed the source");
        }
        if decode(&plain[..plain.len() - 1]).is_ok() {
            panic!("a truncated plain payload decoded");
        }
    }

    #[test]
    fn malformed_streams_are_rejected() {
        let source = image(48, 24);
        let good = encode(&source, SourceCoding::Framed).unwrap();
        if let Err(e) = decode(&good) {
            panic!("the unaltered stream must decode: {e}");
        }
        let head_len = u32::from_le_bytes([good[8], good[9], good[10], good[11]]) as usize;
        let payload = &good[PREFIX_BYTES + head_len..];
        let restamp = |change: &dyn Fn(&mut SourceHeader)| {
            let mut header = source.header.clone();
            change(&mut header);
            let mut head = Vec::new();
            header::write(&header, None, &mut head).unwrap();
            assemble(MAGIC, &head, payload)
        };
        let grid = |level, origin| ContextGrid {
            level,
            origin,
            dims: (4, 3),
        };
        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        let mut bad_version = good.clone();
        bad_version[4] = 9;
        let mut huge_header = good.clone();
        huge_header[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let mut short_header = good.clone();
        short_header[8..12].copy_from_slice(&((head_len - 1) as u32).to_le_bytes());
        for (label, bytes) in [
            ("empty", Vec::new()),
            ("magic", bad_magic),
            ("version", bad_version),
            ("header length", huge_header),
            ("short header", short_header),
            ("truncated payload", good[..good.len() - 4].to_vec()),
            ("taller than the payload", restamp(&|h| h.dims = (48, 25))),
            ("zero dims", restamp(&|h| h.dims = (0, 4))),
            (
                "window outside the frame",
                restamp(&|h| {
                    h.window = Some(SourceWindow {
                        origin: (5995, 0),
                        full: (6000, 4000),
                    })
                }),
            ),
            ("context without a window", restamp(&|h| h.window = None)),
            (
                "context grid wider than its window",
                restamp(&|h| {
                    let mut context = context();
                    context.set(
                        ContextPart::Haze,
                        ContextGrid {
                            level: 2,
                            origin: (0, 0),
                            dims: (40, 5),
                        },
                    );
                    h.context = Some(context);
                }),
            ),
            (
                "context grid outside its level",
                restamp(&|h| {
                    let mut context = context();
                    context.set(ContextPart::Shadows, grid(5, (185, 7)));
                    h.context = Some(context);
                }),
            ),
            (
                "haze without an atmosphere",
                restamp(&|h| h.atmosphere = None),
            ),
            (
                "context past the sample limit",
                restamp(&|h| {
                    let mut context = SourceContext::default();
                    context.set(
                        ContextPart::Haze,
                        ContextGrid {
                            level: 0,
                            origin: (0, 0),
                            dims: (11000, 11000),
                        },
                    );
                    h.dims = (11000, 11000);
                    h.window = Some(SourceWindow {
                        origin: (0, 0),
                        full: (11000, 11000),
                    });
                    h.context = Some(context);
                }),
            ),
        ] {
            if decode(&bytes).is_ok() {
                panic!("{label}: a malformed stream decoded");
            }
        }
    }

    #[test]
    fn the_pixel_limit_admits_the_largest_target_sensors() {
        for (w, h) in [(11648, 8736), (12000, 9000), (1, 1)] {
            if wire_pixels(w, h).is_none() {
                panic!("{w}x{h} is rejected by the wire limit");
            }
        }
        for (w, h) in [(0, 9000), (MAX_PIXELS + 1, 1), (u64::MAX, u64::MAX)] {
            if wire_pixels(w, h).is_some() {
                panic!("{w}x{h} passes the wire limit");
            }
        }
    }

    #[test]
    fn the_wire_limit_is_checked_from_the_header_before_any_payload() {
        let source = image(8, 4);
        let good = encode(&source, SourceCoding::Framed).unwrap();
        let head_len = u32::from_le_bytes([good[8], good[9], good[10], good[11]]) as usize;
        let payload = &good[PREFIX_BYTES + head_len..];
        let restamp = |dims: (u32, u32)| {
            let mut header = source.header.clone();
            header.dims = dims;
            header.window = None;
            header.context = None;
            let mut head = Vec::new();
            header::write(&header, None, &mut head).unwrap();
            assemble(MAGIC, &head, payload)
        };
        let at_target = format!("{:?}", decode(&restamp((12000, 9000))).err());
        if !at_target.contains("payload size") {
            panic!("a 12000x9000 header was refused before its payload: {at_target}");
        }
        let over = format!("{:?}", decode(&restamp((16384, 16384))).err());
        if !over.contains("out of range") {
            panic!("an oversized header was not refused: {over}");
        }
        let mut huge = source.clone();
        huge.header.dims = (16384, 16384);
        huge.rgb_f16 = Vec::new();
        if encode(&huge, SourceCoding::Framed).is_ok() {
            panic!("an oversized source encoded");
        }
    }
}
