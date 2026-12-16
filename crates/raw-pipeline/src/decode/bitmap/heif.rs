use libheif_rs::{ColorSpace, HeifContext, HeifError, HeifErrorCode, ImageHandle, RgbChroma};

use super::hdr::{self, HdrEncoding, SdrBase};
use super::{Admit, Bitmap};
use crate::PipelineError;

const PLUGIN_HINT: &str = "; codec plugin missing (install libheif-plugin-libde265 for HEIC, libheif-plugin-dav1d for AVIF)";

fn decode_error(e: HeifError) -> PipelineError {
    let hint = match e.code {
        HeifErrorCode::DecoderPluginError
        | HeifErrorCode::PluginLoadingError
        | HeifErrorCode::UnsupportedFileType => PLUGIN_HINT,
        _ => "",
    };
    PipelineError::Decode(format!("heif decode: {e}{hint}"))
}

fn interleaved_rows<T: Copy>(data: &[T], stride: usize, row: usize, height: usize) -> Vec<T> {
    let mut out = Vec::with_capacity(row * height);
    for y in 0..height {
        out.extend_from_slice(&data[y * stride..y * stride + row]);
    }
    out
}

fn decode_sdr(
    data: &[u8],
    ctx: &HeifContext,
    handle: &ImageHandle,
) -> crate::PipelineResult<Bitmap> {
    let image = crate::libheif::libheif()
        .decode(handle, ColorSpace::Rgb(RgbChroma::Rgb), None)
        .map_err(decode_error)?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| PipelineError::Decode("heif: no interleaved plane".into()))?;
    let rgb = interleaved_rows(plane.data, plane.stride, width * 3, height);
    let base = SdrBase {
        width,
        height,
        rgb8: &rgb,
    };
    let source = hdr::heif::gain_map(data, ctx, handle, &base);
    Ok(Bitmap::rgb8(rgb, width, height).oriented().with_hdr(source))
}

fn decode_hdr(handle: &ImageHandle, encoding: HdrEncoding) -> crate::PipelineResult<Bitmap> {
    let image = crate::libheif::libheif()
        .decode(handle, ColorSpace::Rgb(RgbChroma::HdrRgbLe), None)
        .map_err(decode_error)?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| PipelineError::Decode("heif: no interleaved plane".into()))?;
    let max = ((1u32 << plane.bits_per_pixel.clamp(8, 16)) - 1) as f32;
    let samples: Vec<f32> = plane
        .data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f32::from(u16::from_le_bytes(*b)) / max)
        .collect();
    let signal = interleaved_rows(&samples, plane.stride / 2, width * 3, height);
    let (rgb, source) = hdr::linear(encoding, &signal);
    Ok(Bitmap::linear(rgb, width, height)
        .oriented()
        .with_hdr(Some(source)))
}

pub(super) fn decode_heif(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    crate::libheif::libheif();
    let ctx = HeifContext::read_from_bytes(data)
        .map_err(|e| PipelineError::Decode(format!("heif: {e}")))?;
    let handle = ctx
        .primary_image_handle()
        .map_err(|e| PipelineError::Decode(format!("heif handle: {e}")))?;
    admit(handle.width() as usize, handle.height() as usize)?;
    match hdr::heif::hdr_encoding(&handle) {
        Some(encoding) => decode_hdr(&handle, encoding),
        None => decode_sdr(data, &ctx, &handle),
    }
}
