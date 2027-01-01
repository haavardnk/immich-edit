use std::panic::{AssertUnwindSafe, catch_unwind};

use heifer::{HeifFile, ItemId, Options};

use super::channels::rgba8_to_rgb8;
use super::hdr::{self, HdrEncoding, SdrBase};
use super::{Admit, Bitmap};
use crate::PipelineError;

const MAX_PIXELS: u64 = 1 << 30;

pub(super) fn options(budget: Option<u64>) -> Options {
    // heifer reads 0 as no limit.
    let max_bytes = budget.map_or(0, |bytes| bytes.max(1));
    Options::new()
        .with_max_pixels(MAX_PIXELS)
        .with_max_memory_bytes(max_bytes)
}

fn decode_error(e: heifer::Error) -> PipelineError {
    match e {
        heifer::Error::LimitExceeded(why) => {
            PipelineError::OverBudget(format!("decoding this photo: {why}"))
        }
        _ => PipelineError::Decode(format!("heif decode: {e}")),
    }
}

/// The size before `clap`: heifer decodes the whole image, then crops it.
pub(super) fn coded_size(file: &HeifFile, id: ItemId) -> Result<(u32, u32), heifer::Error> {
    match file.image_size(id)? {
        Some(size) => Ok(size),
        None => heifer::item_info(file, id).map(|info| (info.width, info.height)),
    }
}

fn decode_sdr(data: &[u8], file: &HeifFile, budget: Option<u64>) -> crate::PipelineResult<Bitmap> {
    let image = heifer::decode_rgba8(data, &options(budget)).map_err(decode_error)?;
    let (width, height) = (image.width as usize, image.height as usize);
    let rgb = rgba8_to_rgb8(&image.data);
    drop(image);
    let base = SdrBase {
        width,
        height,
        rgb8: &rgb,
    };
    let source = hdr::heif::gain_map(file, &base, budget);
    Ok(Bitmap::rgb8(rgb, width, height).oriented().with_hdr(source))
}

fn decode_hdr(
    file: &HeifFile,
    encoding: HdrEncoding,
    budget: Option<u64>,
) -> crate::PipelineResult<Bitmap> {
    let image =
        heifer::decode_item(file, file.primary_id, &options(budget)).map_err(decode_error)?;
    let (width, height) = (image.width as usize, image.height as usize);
    let signal = hdr::heif::unit_rgb(&image);
    drop(image);
    let (rgb, source) = hdr::linear(encoding, &signal);
    Ok(Bitmap::linear(rgb, width, height)
        .oriented()
        .with_hdr(Some(source)))
}

fn decode(data: &[u8], admit: Admit, budget: Option<u64>) -> crate::PipelineResult<Bitmap> {
    let file = HeifFile::parse(data).map_err(|e| PipelineError::Decode(format!("heif: {e}")))?;
    let (width, height) = coded_size(&file, file.primary_id).map_err(decode_error)?;
    admit(width as usize, height as usize)?;
    match hdr::heif::hdr_encoding(&file) {
        Some(encoding) => decode_hdr(&file, encoding, budget),
        None => decode_sdr(data, &file, budget),
    }
}

pub(super) fn decode_heif(
    data: &[u8],
    admit: Admit,
    budget: Option<u64>,
) -> crate::PipelineResult<Bitmap> {
    catch_unwind(AssertUnwindSafe(|| decode(data, admit, budget))).unwrap_or_else(|_| {
        Err(PipelineError::Unsupported(
            "heifer panicked decoding".into(),
        ))
    })
}
