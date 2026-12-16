use super::{ImageRgb8, ImageRgba8};
use crate::PipelineError;
use crate::frame::{JpegSubsampling, OutputColorSpace, OutputFormat};
use crate::hdr::GainPlane;
use crate::jpeg::gain_map;
use crate::jpeg::segment::{EXIF_SIGNATURE, SEGMENT_MAX, tagged};
use crate::metadata::exif::ExifBlock;

pub const EXIF_BUDGET: usize = SEGMENT_MAX - EXIF_SIGNATURE.len();

fn turbo_subsamp(subsampling: JpegSubsampling) -> turbojpeg::Subsamp {
    match subsampling {
        JpegSubsampling::Chroma420 => turbojpeg::Subsamp::Sub2x2,
        JpegSubsampling::Chroma444 => turbojpeg::Subsamp::None,
    }
}

pub fn encode_jpeg_rgb(
    img: ImageRgb8<'_>,
    quality: i32,
    subsampling: JpegSubsampling,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let image = turbojpeg::Image {
        pixels: img.rgb,
        width: img.width as usize,
        pitch: img.width as usize * 3,
        height: img.height as usize,
        format: turbojpeg::PixelFormat::RGB,
    };
    compress(image, quality, subsampling, cs, exif)
}

pub fn encode_jpeg_rgba(
    img: ImageRgba8<'_>,
    quality: i32,
    subsampling: JpegSubsampling,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let image = turbojpeg::Image {
        pixels: img.rgba,
        width: img.width as usize,
        pitch: img.width as usize * 4,
        height: img.height as usize,
        format: turbojpeg::PixelFormat::RGBA,
    };
    compress(image, quality, subsampling, cs, exif)
}

fn compress(
    image: turbojpeg::Image<&[u8]>,
    quality: i32,
    subsampling: JpegSubsampling,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let jpeg = turbojpeg::compress(image, quality, turbo_subsamp(subsampling))
        .map_err(|e| PipelineError::Encode(format!("{e}")))?;
    tagged(&jpeg, exif.map(|e| e.tiff.as_slice()), cs.icc_profile())
}

pub fn encode_jpeg_gray(
    gray: &[u8],
    width: u32,
    height: u32,
    quality: i32,
) -> crate::PipelineResult<Vec<u8>> {
    let image = turbojpeg::Image {
        pixels: gray,
        width: width as usize,
        pitch: width as usize,
        height: height as usize,
        format: turbojpeg::PixelFormat::GRAY,
    };
    turbojpeg::compress(image, quality, turbojpeg::Subsamp::Gray)
        .map(|jpeg| jpeg.to_vec())
        .map_err(|e| PipelineError::Encode(format!("gain map: {e}")))
}

pub fn attach_gain_map(
    primary: &[u8],
    plane: &GainPlane,
    quality: i32,
) -> crate::PipelineResult<Vec<u8>> {
    gain_map::attach(primary, plane, quality, encode_jpeg_gray)
}

pub fn attach_to_output(
    bytes: Vec<u8>,
    size: (u32, u32),
    output: &OutputFormat,
    plane: Option<&GainPlane>,
) -> crate::PipelineResult<Vec<u8>> {
    let (Some(plane), OutputFormat::Jpeg { quality, .. }) = (plane, output) else {
        return Ok(bytes);
    };
    if (plane.width, plane.height) != size {
        return Err(PipelineError::Encode(format!(
            "gain map: {}x{} plane for a {}x{} image",
            plane.width, plane.height, size.0, size.1
        )));
    }
    attach_gain_map(&bytes, plane, i32::from(*quality))
}
