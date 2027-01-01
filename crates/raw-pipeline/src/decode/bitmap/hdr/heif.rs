use std::panic::catch_unwind;
use std::sync::Arc;

use half::f16;
use heifer::{APPLE_GAIN_MAP, HeifFile, Image, ItemId};
use heifer_isobmff::boxes::{ColorInfo, Property};
use kamadak_exif::{In, Reader, Tag, Value};

use super::apple;
use super::orient::{Transform, like_primary};
use super::params::GainMapParams;
use super::plane::{GainImage, SdrBase, source_gain};
use super::transfer::HdrEncoding;
use crate::decode::bitmap::heif::{coded_size, options};
use crate::hdr::{SourceGain, SourceHdr, SourceHdrKind};
use crate::math::srgb_to_linear;

const TMAP_VERSION: u8 = 0;
const MAX_TRANSFORMS: usize = 8;
/// A coded picture can be up to a block larger than the image, on each side.
const LARGEST_BLOCK: u64 = 64;

fn properties<'a>(file: &'a HeifFile, id: ItemId) -> impl Iterator<Item = &'a Property> {
    file.item_properties(id).into_iter().flatten()
}

pub(in crate::decode) fn hdr_encoding(file: &HeifFile) -> Option<HdrEncoding> {
    let nclx = properties(file, file.primary_id).find_map(|p| match p {
        Property::Color(ColorInfo::Nclx {
            primaries,
            transfer,
            ..
        }) => Some((*primaries, *transfer)),
        _ => None,
    });
    if let Some((primaries, transfer)) = nclx {
        return HdrEncoding::from_cicp(primaries.try_into().ok()?, transfer.try_into().ok()?);
    }
    HdrEncoding::from_icc(file.icc_profile(file.primary_id).ok()??)
}

pub(in crate::decode) fn unit_rgb(image: &Image) -> Vec<f32> {
    let max = f32::from(image.max_value());
    let pixels = image.data.as_chunks::<4>().0.iter();
    pixels
        .flat_map(|&[r, g, b, _]| [r, g, b])
        .map(|v| f32::from(v) / max)
        .collect()
}

fn decode_gain(
    file: &HeifFile,
    id: ItemId,
    base: &SdrBase,
    budget: Option<u64>,
) -> Option<GainImage> {
    let info = heifer::item_info(file, id).ok()?;
    if info.width as usize > base.width || info.height as usize > base.height {
        return None;
    }
    // The size above is after `clap`, but the whole gain map is decoded.
    let (width, height) = coded_size(file, file.primary_id).ok()?;
    let max_pixels =
        (u64::from(width) + LARGEST_BLOCK).saturating_mul(u64::from(height) + LARGEST_BLOCK);
    let options = options(budget).with_max_pixels(max_pixels);
    let image = heifer::decode_item(file, id, &options).ok()?;
    let gain = GainImage {
        width: image.width as usize,
        height: image.height as usize,
        channels: 3,
        recovery: unit_rgb(&image),
    };
    Some(like_primary(
        gain,
        &transforms(file, file.primary_id),
        &transforms(file, id),
    ))
}

fn transforms(file: &HeifFile, id: ItemId) -> Vec<Transform> {
    properties(file, id)
        .filter_map(|p| match p {
            Property::Rotation(0) => None,
            Property::Rotation(quarters) => Some(Transform::RotateCcw(90 * u16::from(*quarters))),
            Property::Mirror(true) => Some(Transform::MirrorTopBottom),
            Property::Mirror(false) => Some(Transform::MirrorLeftRight),
            _ => None,
        })
        .take(MAX_TRANSFORMS)
        .collect()
}

fn tone_map(file: &HeifFile) -> Option<(ItemId, ItemId)> {
    let tmap = file.items.iter().find(|i| i.item_type.0 == *b"tmap")?.id;
    match file.referenced_items(tmap, b"dimg") {
        [base, gain_map] if *base == file.primary_id => Some((tmap, *gain_map)),
        _ => None,
    }
}

fn iso(file: &HeifFile, base: &SdrBase, budget: Option<u64>) -> Option<SourceHdr> {
    let (tmap, gain_map) = tone_map(file)?;
    let data = file.item_data(tmap).ok()?;
    let (version, metadata) = data.split_first()?;
    if *version != TMAP_VERSION {
        return None;
    }
    let params = GainMapParams::from_iso(metadata)?;
    let image = decode_gain(file, gain_map, base, budget)?;
    let gain = source_gain(&params, &image, base);
    Some(SourceHdr {
        kind: SourceHdrKind::GainMap,
        headroom_stops: params.headroom_stops(),
        gain: Some(Arc::new(gain)),
    })
}

fn maker_note(file: &HeifFile) -> Option<Vec<u8>> {
    let exif = Reader::new()
        .read_raw(file.exif(file.primary_id).ok()??)
        .ok()?;
    match &exif.get_field(Tag::MakerNote, In::PRIMARY)?.value {
        Value::Undefined(bytes, _) => Some(bytes.clone()),
        _ => None,
    }
}

fn apple_gain_map(file: &HeifFile) -> Option<ItemId> {
    file.auxiliary_items(file.primary_id)
        .into_iter()
        .find(|&aux| {
            properties(file, aux)
                .any(|p| matches!(p, Property::AuxiliaryType(urn) if urn == APPLE_GAIN_MAP))
        })
}

fn apple(file: &HeifFile, base: &SdrBase, budget: Option<u64>) -> Option<SourceHdr> {
    let stops = apple::headroom_stops(&maker_note(file)?)?;
    let image = decode_gain(file, apple_gain_map(file)?, base, budget)?;
    let scale = stops.exp2() - 1.0;
    let log2 = image
        .recovery
        .as_chunks::<3>()
        .0
        .iter()
        .map(|px| f16::from_f32((1.0 + scale * srgb_to_linear(px[1])).log2()))
        .collect();
    let gain = SourceGain {
        width: image.width as u32,
        height: image.height as u32,
        log2,
    };
    Some(SourceHdr {
        kind: SourceHdrKind::GainMap,
        headroom_stops: stops,
        gain: Some(Arc::new(gain)),
    })
}

pub(in crate::decode) fn gain_map(
    file: &HeifFile,
    base: &SdrBase,
    budget: Option<u64>,
) -> Option<SourceHdr> {
    iso(file, base, budget).or_else(|| apple(file, base, budget))
}

fn kind(meta: &[u8]) -> Option<SourceHdrKind> {
    let file = HeifFile::parse(meta).ok()?;
    if let Some(encoding) = hdr_encoding(&file) {
        return Some(encoding.kind());
    }
    let gain_map = apple_gain_map(&file).is_some() || tone_map(&file).is_some();
    gain_map.then_some(SourceHdrKind::GainMap)
}

pub(in crate::decode) fn announced(meta: &[u8]) -> Option<SourceHdrKind> {
    catch_unwind(|| kind(meta)).ok()?
}

#[cfg(test)]
mod tests;
