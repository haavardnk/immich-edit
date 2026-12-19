use super::params::GainMapParams;
use super::plane::GainImage;

const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const MPF: &[u8] = b"MPF\0";
const ISO: &[u8] = b"urn:iso:std:iso:ts:21496:-1\0";
const APP1: u8 = 0xE1;
const APP2: u8 = 0xE2;
const SOS: u8 = 0xDA;
const MP_ENTRY: u16 = 0xB002;
const ENTRY_BYTES: usize = 16;
const CONTAINER_NS: &str = "http://ns.google.com/photos/1.0/container/";
const ITEM_NS: &str = "http://ns.google.com/photos/1.0/container/item/";
const HDRGM_NS: &str = "http://ns.adobe.com/hdr-gain-map/1.0/";

struct Segment<'a> {
    marker: u8,
    at: usize,
    payload: &'a [u8],
}

fn segments(jpeg: &[u8]) -> impl Iterator<Item = Segment<'_>> {
    let mut at = 2;
    std::iter::from_fn(move || {
        let [0xFF, marker, hi, lo] = *jpeg.get(at..at + 4)? else {
            return None;
        };
        if marker == SOS {
            return None;
        }
        let len = usize::from(u16::from_be_bytes([hi, lo]));
        let payload = jpeg.get(at + 4..(at + 2 + len).max(at + 4))?;
        let segment = Segment {
            marker,
            at,
            payload,
        };
        at += 2 + len;
        Some(segment)
    })
}

fn find<'a>(jpeg: &'a [u8], marker: u8, signature: &[u8]) -> Option<Segment<'a>> {
    segments(jpeg).find(|s| s.marker == marker && s.payload.starts_with(signature))
}

struct Tiff<'a> {
    bytes: &'a [u8],
    big: bool,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let b: [u8; 2] = self.bytes.get(at..at + 2)?.try_into().ok()?;
        Some(if self.big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    }

    fn u32(&self, at: usize) -> Option<usize> {
        let b: [u8; 4] = self.bytes.get(at..at + 4)?.try_into().ok()?;
        let v = if self.big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        };
        usize::try_from(v).ok()
    }
}

fn mpf_secondary(jpeg: &[u8]) -> Option<&[u8]> {
    let segment = find(jpeg, APP2, MPF)?;
    let header = segment.at + 4 + MPF.len();
    let bytes = segment.payload.get(MPF.len()..)?;
    let big = match bytes.get(..4)? {
        b"MM\0*" => true,
        b"II*\0" => false,
        _ => return None,
    };
    let tiff = Tiff { bytes, big };
    let ifd = tiff.u32(4)?;
    let count = usize::from(tiff.u16(ifd)?);
    let tag = (0..count)
        .map(|i| ifd + 2 + 12 * i)
        .find(|&t| tiff.u16(t) == Some(MP_ENTRY))?;
    let length = tiff.u32(tag + 4)?;
    let entries = tiff.u32(tag + 8)?;
    (1..length / ENTRY_BYTES).find_map(|i| {
        let entry = entries + i * ENTRY_BYTES;
        let size = tiff.u32(entry + 4)?;
        let offset = tiff.u32(entry + 8)?;
        let start = header.checked_add(offset)?;
        let image = jpeg.get(start..start.checked_add(size)?)?;
        image.starts_with(&[0xFF, 0xD8]).then_some(image)
    })
}

fn xmp(jpeg: &[u8]) -> Option<roxmltree::Document<'_>> {
    let xmp = find(jpeg, APP1, XMP)?;
    let text = std::str::from_utf8(&xmp.payload[XMP.len()..]).ok()?;
    roxmltree::Document::parse(text.trim_end_matches('\0')).ok()
}

fn container_gain_map(doc: &roxmltree::Document) -> Option<usize> {
    doc.descendants()
        .filter(|n| n.tag_name().name() == "Item" && n.tag_name().namespace() == Some(CONTAINER_NS))
        .find(|n| n.attribute((ITEM_NS, "Semantic")) == Some("GainMap"))?
        .attribute((ITEM_NS, "Length"))?
        .parse()
        .ok()
}

fn names_gain_map(doc: &roxmltree::Document) -> bool {
    doc.descendants().any(|n| {
        n.tag_name().namespace() == Some(HDRGM_NS)
            || n.attributes().any(|a| a.namespace() == Some(HDRGM_NS))
    })
}

fn header_len(jpeg: &[u8]) -> Result<usize, usize> {
    let mut at = 2;
    loop {
        let Some(bytes) = jpeg.get(at..at + 4) else {
            return Err(at + 4);
        };
        let &[0xFF, marker, hi, lo] = bytes else {
            return Ok(at);
        };
        if marker == SOS {
            return Ok(at);
        }
        let end = at + 2 + usize::from(u16::from_be_bytes([hi, lo]));
        if end > jpeg.len() {
            return Err(end + 4);
        }
        at = end;
    }
}

pub(in crate::decode) fn announces_gain_map(jpeg: &[u8]) -> Result<bool, usize> {
    let header = &jpeg[..header_len(jpeg)?];
    let doc = xmp(header);
    let container = doc.as_ref().and_then(container_gain_map).is_some();
    let secondary = container || find(header, APP2, MPF).is_some();
    let params =
        container || find(header, APP2, ISO).is_some() || doc.as_ref().is_some_and(names_gain_map);
    Ok(secondary && params)
}

fn container_secondary(jpeg: &[u8]) -> Option<&[u8]> {
    let length = container_gain_map(&xmp(jpeg)?)?;
    let start = jpeg.len().checked_sub(length)?;
    let image = &jpeg[start..];
    image.starts_with(&[0xFF, 0xD8]).then_some(image)
}

fn params(gain_map: &[u8]) -> Option<GainMapParams> {
    let iso = find(gain_map, APP2, ISO)
        .and_then(|s| GainMapParams::from_iso(s.payload.get(ISO.len()..)?));
    iso.or_else(|| {
        let xmp = find(gain_map, APP1, XMP)?;
        GainMapParams::from_xmp(&xmp.payload[XMP.len()..])
    })
}

fn decode(gain_map: &[u8], limit: (usize, usize)) -> Option<GainImage> {
    let mut decompressor = turbojpeg::Decompressor::new().ok()?;
    let header = decompressor.read_header(gain_map).ok()?;
    let (format, channels) = match header.colorspace {
        turbojpeg::Colorspace::Gray => (turbojpeg::PixelFormat::GRAY, 1),
        _ => (turbojpeg::PixelFormat::RGB, 3),
    };
    let (width, height) = (header.width, header.height);
    if width > limit.0 || height > limit.1 {
        return None;
    }
    let mut pixels = vec![0u8; width.checked_mul(height)?.checked_mul(channels)?];
    let image = turbojpeg::Image {
        pixels: pixels.as_mut_slice(),
        width,
        pitch: width * channels,
        height,
        format,
    };
    decompressor.decompress(gain_map, image).ok()?;
    GainImage::from_u8(width, height, channels, &pixels)
}

pub(in crate::decode) fn gain_map(
    jpeg: &[u8],
    limit: (usize, usize),
) -> Option<(GainMapParams, GainImage)> {
    let secondary = mpf_secondary(jpeg).or_else(|| container_secondary(jpeg))?;
    let params = params(secondary)?;
    Some((params, decode(secondary, limit)?))
}

#[cfg(test)]
mod tests;
