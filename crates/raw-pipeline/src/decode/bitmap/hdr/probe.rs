use super::{heif, jpeg, jxl};
use crate::decode::bitmap::sniff::{InputFormat, sniff_format};
use crate::hdr::SourceHdrKind;

const MIN_HEAD: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdrProbe {
    Hdr(SourceHdrKind),
    Sdr,
    Short(usize),
}

fn be_u64(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

fn meta_boxes(head: &[u8]) -> Result<Vec<u8>, usize> {
    let mut kept = Vec::new();
    let mut at = 0;
    loop {
        if at >= head.len() {
            return Err(at.saturating_add(MIN_HEAD));
        }
        let Some(&[s0, s1, s2, s3, k0, k1, k2, k3]) = head.get(at..at + 8) else {
            return Err(at + MIN_HEAD);
        };
        let size = match u32::from_be_bytes([s0, s1, s2, s3]) {
            0 => return Ok(kept),
            1 => match head.get(at + 8..at + 16).and_then(be_u64) {
                Some(size) => size,
                None => return Err(at + MIN_HEAD),
            },
            size => u64::from(size),
        };
        let Some(end) = usize::try_from(size)
            .ok()
            .and_then(|size| at.checked_add(size))
            .filter(|&end| end >= at + 8)
        else {
            return Ok(kept);
        };
        let kind = [k0, k1, k2, k3];
        if matches!(&kind, b"ftyp" | b"meta") {
            let Some(whole) = head.get(at..end) else {
                return Err(end);
            };
            kept.extend_from_slice(whole);
            if &kind == b"meta" {
                return Ok(kept);
            }
        }
        at = end;
    }
}

pub fn probe_hdr(head: &[u8]) -> HdrProbe {
    if head.len() < MIN_HEAD {
        return HdrProbe::Short(MIN_HEAD);
    }
    match sniff_format(head) {
        Some(InputFormat::Jpeg) => match jpeg::announces_gain_map(head) {
            Ok(true) => HdrProbe::Hdr(SourceHdrKind::GainMap),
            Ok(false) => HdrProbe::Sdr,
            Err(needed) => HdrProbe::Short(needed),
        },
        Some(InputFormat::Heif) => match meta_boxes(head) {
            Ok(meta) => heif::announced(&meta).map_or(HdrProbe::Sdr, HdrProbe::Hdr),
            Err(needed) => HdrProbe::Short(needed),
        },
        Some(InputFormat::Jxl) => match jxl::announced(head) {
            Ok(encoding) => encoding.map_or(HdrProbe::Sdr, |e| HdrProbe::Hdr(e.kind())),
            Err(jxl::NeedsInput) => HdrProbe::Short(head.len() * 2),
        },
        _ => HdrProbe::Sdr,
    }
}
