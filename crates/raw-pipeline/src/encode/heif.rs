use heifer::image_crate::HeifEncoder;
use heifer::{EncodeCodec, EncodeOptions};
use image::{ExtendedColorType, ImageEncoder};

use super::ImageRgb8;
use crate::PipelineError;
use crate::frame::OutputColorSpace;
use crate::metadata::exif::ExifBlock;

/// HEIC qualities that look alike in libheif, which presets were saved for, and in heifer.
const HEIC_QUALITIES: [(f32, f32); 5] = [
    (45.0, 76.0),
    (55.0, 83.0),
    (65.0, 90.0),
    (75.0, 96.0),
    (100.0, 100.0),
];
/// Each thread holds memory of its own, and `working_set` counts what up to this many need.
const MAX_THREADS: usize = 64;

fn codec_quality(quality: u8, codec: EncodeCodec) -> u8 {
    if codec != EncodeCodec::Hevc {
        return quality;
    }
    let quality = f32::from(quality.min(100));
    let after = HEIC_QUALITIES[1..4]
        .iter()
        .filter(|(old, _)| quality > *old)
        .count();
    let ((x0, y0), (x1, y1)) = (HEIC_QUALITIES[after], HEIC_QUALITIES[after + 1]);
    (y0 + (quality - x0) * (y1 - y0) / (x1 - x0)).round() as u8
}

fn options(quality: u8, codec: EncodeCodec) -> EncodeOptions {
    EncodeOptions::new()
        .with_quality(codec_quality(quality, codec))
        .with_codec(codec)
        .with_max_threads(MAX_THREADS)
}

fn encode(
    pixels: &[u8],
    (width, height): (u32, u32),
    color: ExtendedColorType,
    options: EncodeOptions,
    icc: Option<&[u8]>,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = HeifEncoder::with_options(&mut out, options);
    if let Some(icc) = icc {
        encoder
            .set_icc_profile(icc.to_vec())
            .map_err(|e| PipelineError::Encode(format!("heif icc: {e}")))?;
    }
    if let Some(exif) = exif {
        encoder
            .set_exif_metadata(exif.tiff.clone())
            .map_err(|e| PipelineError::Encode(format!("heif exif: {e}")))?;
    }
    encoder
        .write_image(pixels, width, height, color)
        .map_err(|e| PipelineError::Encode(format!("heif encode: {e}")))?;
    Ok(out)
}

fn encode_rgb(
    img: ImageRgb8<'_>,
    quality: u8,
    codec: EncodeCodec,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode(
        img.rgb,
        (img.width, img.height),
        ExtendedColorType::Rgb8,
        options(quality, codec),
        Some(cs.icc_profile()),
        exif,
    )
}

fn encode_pq(
    pq: &[u16],
    size: (u32, u32),
    quality: u8,
    codec: EncodeCodec,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode(
        bytemuck::cast_slice(pq),
        size,
        ExtendedColorType::Rgb16,
        options(quality, codec).with_hdr_pq(),
        None,
        exif,
    )
}

pub fn encode_avif_rgb(
    img: ImageRgb8<'_>,
    quality: u8,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode_rgb(img, quality, EncodeCodec::Av1, cs, exif)
}

pub fn encode_heic_rgb(
    img: ImageRgb8<'_>,
    quality: u8,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode_rgb(img, quality, EncodeCodec::Hevc, cs, exif)
}

pub fn encode_avif_pq(
    pq: &[u16],
    width: u32,
    height: u32,
    quality: u8,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode_pq(pq, (width, height), quality, EncodeCodec::Av1, exif)
}

pub fn encode_heic_pq(
    pq: &[u16],
    width: u32,
    height: u32,
    quality: u8,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encode_pq(pq, (width, height), quality, EncodeCodec::Hevc, exif)
}

#[cfg(test)]
mod tests {
    use super::{EncodeCodec, codec_quality};

    #[test]
    fn heic_quality_keeps_the_look_of_saved_presets() {
        let heic = |quality| codec_quality(quality, EncodeCodec::Hevc);
        assert_eq!([45, 55, 65, 75, 100].map(heic), [76, 83, 90, 96, 100]);
        assert_eq!([0, 25, 50, 70, 90].map(heic), [45, 62, 80, 93, 98]);
        assert!((1..=100).all(|quality| heic(quality) >= heic(quality - 1)));
        assert_eq!(codec_quality(65, EncodeCodec::Av1), 65);
    }
}
