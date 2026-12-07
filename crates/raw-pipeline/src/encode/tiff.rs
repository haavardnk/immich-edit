use std::io::{Cursor, Seek, Write};

use kamadak_exif::{Context, Field};
use tiff::Directory;
use tiff::encoder::colortype::{self, ColorType};
use tiff::encoder::{
    Compression, DeflateLevel, DirectoryEncoder, TiffEncoder, TiffKindStandard, TiffValue,
};
use tiff::tags::{ByteOrder, Tag, Type};

use super::ImageRgb8;
use crate::PipelineError;
use crate::frame::{OutputColorSpace, TiffCompression};
use crate::metadata::exif::ExifBlock;
use crate::metadata::tags;

pub fn encode_tiff8(
    img: ImageRgb8<'_>,
    compression: TiffCompression,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    write::<colortype::RGB8>(img.width, img.height, img.rgb, compression, cs, exif)
}

pub fn encode_tiff16(
    rgb16: &[u16],
    width: u32,
    height: u32,
    compression: TiffCompression,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    write::<colortype::RGB16>(width, height, rgb16, compression, cs, exif)
}

fn tiff_err(e: tiff::TiffError) -> PipelineError {
    PipelineError::Encode(format!("tiff: {e}"))
}

fn write<C: ColorType>(
    width: u32,
    height: u32,
    data: &[C::Inner],
    compression: TiffCompression,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>>
where
    [C::Inner]: TiffValue,
{
    let expands = compression == TiffCompression::Lzw;
    let mut buf = Vec::with_capacity(super::output_capacity(size_of_val(data), expands));
    let mut enc = TiffEncoder::new(Cursor::new(&mut buf))
        .map_err(tiff_err)?
        .with_compression(match compression {
            TiffCompression::None => Compression::Uncompressed,
            TiffCompression::Lzw => Compression::Lzw,
            TiffCompression::Deflate => Compression::Deflate(DeflateLevel::default()),
        });
    let exif_ifd = exif
        .map(|e| sub_directory(&mut enc, e, Context::Exif))
        .transpose()?
        .flatten();
    let gps_ifd = exif
        .map(|e| sub_directory(&mut enc, e, Context::Gps))
        .transpose()?
        .flatten();
    let mut image = enc.new_image::<C>(width, height).map_err(tiff_err)?;
    let dir = image.encoder();
    dir.write_tag(Tag::IccProfile, cs.icc_profile())
        .map_err(tiff_err)?;
    if let Some(exif) = exif {
        let entries = entries(dir, exif, Context::Tiff)?;
        dir.extend_from(&entries);
    }
    if let Some(offset) = exif_ifd {
        dir.write_tag(Tag::ExifDirectory, offset)
            .map_err(tiff_err)?;
    }
    if let Some(offset) = gps_ifd {
        dir.write_tag(Tag::GpsDirectory, offset).map_err(tiff_err)?;
    }
    image.write_data(data).map_err(tiff_err)?;
    Ok(buf)
}

fn sub_directory<W: Write + Seek>(
    enc: &mut TiffEncoder<W>,
    exif: &ExifBlock,
    group: Context,
) -> crate::PipelineResult<Option<u32>> {
    if fields(exif, group).next().is_none() {
        return Ok(None);
    }
    let mut dir = enc.extra_directory().map_err(tiff_err)?;
    let entries = entries(&mut dir, exif, group)?;
    dir.extend_from(&entries);
    Ok(Some(dir.finish_with_offsets().map_err(tiff_err)?.offset))
}

fn fields(exif: &ExifBlock, group: Context) -> impl Iterator<Item = &Field> {
    exif.tags
        .primary()
        .filter(move |field| field.tag.context() == group)
}

fn entries<W: Write + Seek>(
    dir: &mut DirectoryEncoder<'_, W, TiffKindStandard>,
    exif: &ExifBlock,
    group: Context,
) -> crate::PipelineResult<Directory> {
    let little_endian = matches!(ByteOrder::native(), ByteOrder::LittleEndian);
    fields(exif, group)
        .filter_map(|field| {
            let (code, bytes) = tags::encoded(&field.value, little_endian)?;
            Some((field, Type::from_u16(code)?, bytes))
        })
        .map(|(field, ty, bytes)| {
            let entry = dir.write_entry_bytes(ty, &bytes).map_err(tiff_err)?;
            Ok((Tag::from_u16_exhaustive(field.tag.number()), entry))
        })
        .collect()
}
