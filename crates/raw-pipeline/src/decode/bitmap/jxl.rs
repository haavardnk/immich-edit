use jpegxl_rs::decode::PixelFormat;

use super::Bitmap;
use super::hdr;
use crate::PipelineError;

pub(super) fn decode_jxl(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    let decoder = jpegxl_rs::decoder_builder()
        .pixel_format(PixelFormat {
            num_channels: 3,
            ..Default::default()
        })
        .build()
        .map_err(|e| PipelineError::Decode(format!("jxl init: {e}")))?;
    let Some(encoding) = hdr::jxl::hdr_encoding(data) else {
        let (meta, pixels) = decoder
            .decode_with::<u8>(data)
            .map_err(|e| PipelineError::Decode(format!("jxl decode: {e}")))?;
        return Ok(Bitmap::rgb8(pixels, meta.width as usize, meta.height as usize).oriented());
    };
    let (meta, signal) = decoder
        .decode_with::<f32>(data)
        .map_err(|e| PipelineError::Decode(format!("jxl decode: {e}")))?;
    let (rgb, source) = hdr::linear(encoding, &signal);
    Ok(
        Bitmap::linear(rgb, meta.width as usize, meta.height as usize)
            .oriented()
            .with_hdr(Some(source)),
    )
}
