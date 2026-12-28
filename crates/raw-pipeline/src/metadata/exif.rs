mod raw_metadata;

use kamadak_exif::{Context, Field, Tag, Value};

use super::Corrections;
use super::tags::{self, MAX_TAG_BYTES, Tags};
use crate::PipelineError;
use crate::frame::OrientFlips;

pub use raw_metadata::from_raw_metadata;

pub fn orientation(exif: &Tags) -> Option<OrientFlips> {
    let value = tags::uint(exif.get(Tag::Orientation)?)?;
    Some(match value {
        2 => (false, true, false),
        3 => (false, true, true),
        4 => (false, false, true),
        5 => (true, false, false),
        6 => (true, false, true),
        7 => (true, true, true),
        8 => (true, true, false),
        _ => (false, false, false),
    })
}

const LAYOUT_TAGS: [std::ops::RangeInclusive<u16>; 15] = [
    0x00fe..=0x0103,
    0x0106..=0x010a,
    0x0111..=0x0111,
    0x0115..=0x0119,
    0x011c..=0x011c,
    0x0122..=0x0125,
    0x012d..=0x012d,
    0x013d..=0x0146,
    0x014c..=0x014c,
    0x0150..=0x0156,
    0x015b..=0x015b,
    0x0200..=0x0209,
    0x0211..=0x0214,
    0x8773..=0x8773,
    0x935c..=0x935c,
];
const STRIPPED_TAGS: [u16; 12] = [
    0x014a, 0x02bc, 0x83bb, 0x8649, 0x8769, 0x8825, 0x8828, 0x927c, 0xa005, 0xa20c, 0xa40b, 0xa420,
];
const DNG_PRIVATE: std::ops::RangeInclusive<u16> = 0xc612..=0xc7ff;
const BULKY_TAGS: [u16; 1] = [0x9286];
const CAPTURE_TAGS: [u16; 24] = [
    0x010f, 0x0110, 0x013b, 0x8298, 0x829a, 0x829d, 0x8822, 0x8827, 0x8833, 0x9003, 0x9004, 0x9010,
    0x9011, 0x9012, 0x9204, 0x9207, 0x9209, 0x920a, 0x9291, 0xa402, 0xa403, 0xa405, 0xa433, 0xa434,
];

#[derive(Debug, Clone)]
pub struct ExifBlock {
    pub tags: Tags,
    pub tiff: Vec<u8>,
}

fn is_copyable(field: &Field) -> bool {
    let id = field.tag.number();
    field.tag.context() != Context::Interop
        && field.tag != Tag::Orientation
        && !LAYOUT_TAGS.iter().any(|range| range.contains(&id))
        && !STRIPPED_TAGS.contains(&id)
        && !DNG_PRIVATE.contains(&id)
        && tags::encoded(&field.value, true).is_some_and(|(_, bytes)| bytes.len() <= MAX_TAG_BYTES)
}

fn is_capture_or_gps(field: &Field) -> bool {
    match field.tag.context() {
        Context::Gps => true,
        Context::Tiff | Context::Exif => CAPTURE_TAGS.contains(&field.tag.number()),
        _ => false,
    }
}

fn within_budget(
    fields: &[Field],
    rewritten: &[Field],
    budget: Option<usize>,
) -> crate::PipelineResult<ExifBlock> {
    let stages: [fn(&Field) -> bool; 3] = [
        |_| true,
        |field| !BULKY_TAGS.contains(&field.tag.number()),
        is_capture_or_gps,
    ];
    for keep in stages {
        let tags: Tags = fields
            .iter()
            .filter(|field| keep(field))
            .chain(rewritten)
            .cloned()
            .collect();
        let tiff = tags
            .encode()
            .map_err(|e| PipelineError::Encode(format!("exif: {e}")))?;
        if budget.is_none_or(|limit| tiff.len() <= limit) {
            return Ok(ExifBlock { tags, tiff });
        }
    }
    Err(PipelineError::Encode(
        "exif: capture tags alone exceed the 64 KB APP1 limit".into(),
    ))
}

fn is_filled(field: &Field) -> bool {
    let Value::Ascii(parts) = &field.value else {
        return true;
    };
    let blank = |byte: &u8| *byte == 0 || byte.is_ascii_whitespace();
    !parts.iter().flatten().all(blank)
}

fn is_gps(field: &Field) -> bool {
    field.tag.context() == Context::Gps
}

fn degrees(sign: Option<&Field>, dms: Option<&Field>) -> Option<f64> {
    let parts: Vec<(f64, f64)> = match &dms?.value {
        Value::Rational(v) => v
            .iter()
            .map(|r| (f64::from(r.num), f64::from(r.denom)))
            .collect(),
        Value::SRational(v) => v
            .iter()
            .map(|r| (f64::from(r.num), f64::from(r.denom)))
            .collect(),
        _ => return None,
    };
    if parts.len() != 3 {
        return None;
    }
    let value = parts
        .iter()
        .zip([1.0, 60.0, 3600.0])
        .try_fold(0.0, |sum, (&(num, denom), scale)| {
            (denom != 0.0).then(|| sum + num / denom / scale)
        })?;
    let negative = sign
        .and_then(tags::text)
        .is_some_and(|r| r.starts_with(['S', 'W']));
    Some(if negative { -value } else { value })
}

fn coordinates<'a>(fields: impl Iterator<Item = &'a Field> + Clone) -> Option<(f64, f64)> {
    let find = |tag: Tag| fields.clone().find(|field| field.tag == tag);
    Some((
        degrees(find(Tag::GPSLatitudeRef), find(Tag::GPSLatitude))?,
        degrees(find(Tag::GPSLongitudeRef), find(Tag::GPSLongitude))?,
    ))
}

fn same_place(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> bool {
    const EPSILON: f64 = 1e-6;
    matches!((a, b), (Some(a), Some(b)) if (a.0 - b.0).abs() < EPSILON && (a.1 - b.1).abs() < EPSILON)
}

pub fn block(
    exif: &Tags,
    location: bool,
    corrections: &Corrections,
    budget: Option<usize>,
    srgb: bool,
    (width, height): (u32, u32),
) -> crate::PipelineResult<ExifBlock> {
    let source: Vec<&Field> = exif.primary().collect();
    let overrides = corrections.overrides();
    let cleared = corrections.cleared();
    let location = location && !corrections.removes_location();
    let moved = overrides.iter().any(is_gps)
        && !same_place(
            coordinates(source.iter().copied()),
            coordinates(overrides.iter()),
        );
    let credit: Vec<Field> = corrections
        .credit
        .tags()
        .into_iter()
        .filter(|field| {
            !source
                .iter()
                .any(|own| own.tag == field.tag && is_filled(own))
        })
        .collect();
    let fields: Vec<Field> = source
        .into_iter()
        .filter(|field| is_copyable(field) && !cleared.contains(&field.tag.number()))
        .filter(|field| !(is_gps(field) && (!location || moved)))
        .cloned()
        .collect();
    let corrected = overrides
        .into_iter()
        .filter(|field| !is_gps(field) || (location && moved));
    let rewritten: Vec<Field> = [
        tags::short(Tag::Orientation, vec![1]),
        tags::short(Tag::ColorSpace, vec![if srgb { 1 } else { 0xffff }]),
        tags::long(Tag::PixelXDimension, vec![width]),
        tags::long(Tag::PixelYDimension, vec![height]),
        tags::ascii(Tag::Software, &format!("immich-edit {}", crate::version())),
    ]
    .into_iter()
    .chain(corrected)
    .chain(credit)
    .collect();
    within_budget(&fields, &rewritten, budget)
}

#[cfg(test)]
mod tests;
