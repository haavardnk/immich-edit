use super::Bitmap;
use super::channels::rgba8_to_rgb8;
use crate::PipelineError;

pub(super) fn decode_webp(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    let decoder = webp::Decoder::new(data);
    let webp_image = decoder
        .decode()
        .ok_or_else(|| PipelineError::Decode("webp decode failed".into()))?;
    let width = webp_image.width() as usize;
    let height = webp_image.height() as usize;
    let bytes = webp_image.to_vec();
    let rgb = if webp_image.is_alpha() {
        rgba8_to_rgb8(&bytes)
    } else {
        bytes
    };
    Ok(Bitmap::rgb8(rgb, width, height))
}

pub(super) fn decode_via_image_crate(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    let img =
        image::load_from_memory(data).map_err(|e| PipelineError::Decode(format!("image: {e}")))?;
    let rgb = img.to_rgb8();
    let width = rgb.width() as usize;
    let height = rgb.height() as usize;
    Ok(Bitmap::rgb8(rgb.into_raw(), width, height))
}
