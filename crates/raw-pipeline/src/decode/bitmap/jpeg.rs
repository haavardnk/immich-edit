use super::hdr::{self, SdrBase};
use super::{Admit, Bitmap};
use crate::PipelineError;

pub(super) fn decode_jpeg(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    let mut decompressor = turbojpeg::Decompressor::new()
        .map_err(|e| PipelineError::Decode(format!("jpeg init: {e}")))?;
    let header = decompressor
        .read_header(data)
        .map_err(|e| PipelineError::Decode(format!("jpeg header: {e}")))?;
    let width = header.width;
    let height = header.height;
    admit(width, height)?;
    let mut rgb_buf = vec![0u8; width * height * 3];
    let image = turbojpeg::Image {
        pixels: rgb_buf.as_mut_slice(),
        width,
        pitch: width * 3,
        height,
        format: turbojpeg::PixelFormat::RGB,
    };
    decompressor
        .decompress(data, image)
        .map_err(|e| PipelineError::Decode(format!("jpeg decompress: {e}")))?;
    let source = hdr::from_jpeg(
        data,
        &SdrBase {
            width,
            height,
            rgb8: &rgb_buf,
        },
    );
    Ok(Bitmap::rgb8(rgb_buf, width, height).with_hdr(source))
}
