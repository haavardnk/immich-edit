use std::sync::Arc;

use half::f16;
use kamadak_exif::{In, Reader, Tag, Value};
use libheif_rs::{ColorSpace, HeifContext, ImageHandle, RgbChroma};

use super::apple;
use super::heif_items::Items;
use super::orient::like_primary;
use super::params::GainMapParams;
use super::plane::{GainImage, SdrBase, source_gain};
use super::transfer::HdrEncoding;
use crate::hdr::{SourceGain, SourceHdr, SourceHdrKind};
use crate::math::srgb_to_linear;

const APPLE_GAIN_MAP: &str = "urn:com:apple:photo:2020:aux:hdrgainmap";
const TMAP_VERSION: u8 = 0;
const EXIF_OFFSET: usize = 4;

pub(in crate::decode) fn hdr_encoding(handle: &ImageHandle) -> Option<HdrEncoding> {
    if let Some(nclx) = handle.color_profile_nclx() {
        return HdrEncoding::from_cicp(
            nclx.color_primaries() as u8,
            nclx.transfer_characteristics() as u8,
        );
    }
    HdrEncoding::from_icc(&handle.color_profile_raw()?.data)
}

fn decode_rgb8(handle: &ImageHandle) -> Option<(usize, usize, Vec<u8>)> {
    let image = crate::libheif::libheif()
        .decode(handle, ColorSpace::Rgb(RgbChroma::Rgb), None)
        .ok()?;
    let (width, height) = (image.width() as usize, image.height() as usize);
    let planes = image.planes();
    let plane = planes.interleaved?;
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let at = y * plane.stride;
        rgb.extend_from_slice(plane.data.get(at..at + width * 3)?);
    }
    Some((width, height, rgb))
}

fn decode_gain(handle: &ImageHandle) -> Option<GainImage> {
    let (width, height, rgb) = decode_rgb8(handle)?;
    GainImage::from_u8(width, height, 3, &rgb)
}

fn within(handle: &ImageHandle, base: &SdrBase) -> bool {
    handle.width() as usize <= base.width && handle.height() as usize <= base.height
}

fn iso(data: &[u8], ctx: &HeifContext, base: &SdrBase) -> Option<SourceHdr> {
    let items = Items::read(data)?;
    let tone_map = items.tone_map()?;
    if Some(tone_map.base) != items.primary() {
        return None;
    }
    let (version, metadata) = tone_map.metadata.split_first()?;
    if *version != TMAP_VERSION {
        return None;
    }
    let params = GainMapParams::from_iso(metadata)?;
    let handle = ctx.image_handle(tone_map.gain_map).ok()?;
    if !within(&handle, base) {
        return None;
    }
    let image = like_primary(
        decode_gain(&handle)?,
        &items.transforms(tone_map.base),
        &items.transforms(tone_map.gain_map),
    );
    let gain = source_gain(&params, &image, base);
    Some(SourceHdr {
        kind: SourceHdrKind::GainMap,
        headroom_stops: params.headroom_stops(),
        gain: Some(Arc::new(gain)),
    })
}

fn maker_note(primary: &ImageHandle) -> Option<Vec<u8>> {
    let count = usize::try_from(primary.number_of_metadata_blocks(b"Exif")).ok()?;
    let mut ids = vec![0; count];
    let found = primary.metadata_block_ids(&mut ids, b"Exif");
    ids.truncate(found);
    let block = ids.into_iter().find_map(|id| primary.metadata(id).ok())?;
    let skip = u32::from_be_bytes(block.get(..EXIF_OFFSET)?.try_into().ok()?) as usize;
    let tiff = block.get(EXIF_OFFSET.checked_add(skip)?..)?;
    let exif = Reader::new().read_raw(tiff.to_vec()).ok()?;
    match &exif.get_field(Tag::MakerNote, In::PRIMARY)?.value {
        Value::Undefined(bytes, _) => Some(bytes.clone()),
        _ => None,
    }
}

fn apple_gain_map(primary: &ImageHandle) -> Option<ImageHandle> {
    primary
        .auxiliary_images(None)
        .into_iter()
        .find(|aux| aux.auxiliary_type().is_ok_and(|t| t == APPLE_GAIN_MAP))
}

fn apple(data: &[u8], primary: &ImageHandle, base: &SdrBase) -> Option<SourceHdr> {
    let stops = apple::headroom_stops(&maker_note(primary)?)?;
    let handle = apple_gain_map(primary)?;
    if !within(&handle, base) {
        return None;
    }
    let items = Items::read(data)?;
    let image = like_primary(
        decode_gain(&handle)?,
        &items.transforms(primary.item_id()),
        &items.transforms(handle.item_id()),
    );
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
    data: &[u8],
    ctx: &HeifContext,
    primary: &ImageHandle,
    base: &SdrBase,
) -> Option<SourceHdr> {
    iso(data, ctx, base).or_else(|| apple(data, primary, base))
}

pub(in crate::decode) fn announced(meta: &[u8]) -> Option<SourceHdrKind> {
    crate::libheif::libheif();
    let ctx = HeifContext::read_from_bytes(meta).ok()?;
    let primary = ctx.primary_image_handle().ok()?;
    if let Some(encoding) = hdr_encoding(&primary) {
        return Some(encoding.kind());
    }
    let gain_map = apple_gain_map(&primary).is_some()
        || Items::read(meta).is_some_and(|items| items.tone_maps_primary());
    gain_map.then_some(SourceHdrKind::GainMap)
}
