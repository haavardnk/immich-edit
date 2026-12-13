use jpegxl_rs::encode::{ColorEncoding, JxlEncoder, Metadata};
use jpegxl_sys::color::color_encoding::{
    JxlColorEncoding, JxlColorSpace, JxlPrimaries, JxlRenderingIntent, JxlTransferFunction,
    JxlWhitePoint,
};

use super::ImageRgb8;
use crate::PipelineError;
use crate::color::Transfer;
use crate::frame::OutputColorSpace;
use crate::metadata::exif::ExifBlock;

const EXIF_TIFF_OFFSET: [u8; 4] = [0; 4];

pub fn encode_jxl8(
    img: ImageRgb8<'_>,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encoder(cs, exif)?
        .encode::<u8>(img.rgb, img.width, img.height)
        .map_err(|e| PipelineError::Encode(format!("jxl: {e}")))
}

pub fn encode_jxl16(
    rgb16: &[u16],
    width: u32,
    height: u32,
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    encoder(cs, exif)?
        .encode::<u16>(rgb16, width, height)
        .map_err(|e| PipelineError::Encode(format!("jxl: {e}")))
}

pub fn encode_jxl_pq(
    pq: &[u16],
    width: u32,
    height: u32,
    peak_nits: f32,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let encoder = jpegxl_rs::encoder_builder()
        .color_encoding(pq_encoding())
        .target_intensity(peak_nits)
        .build()
        .map_err(|e| PipelineError::Encode(format!("jxl: {e}")))?;
    with_exif(encoder, exif)
        .encode::<u16>(pq, width, height)
        .map_err(|e| PipelineError::Encode(format!("jxl: {e}")))
}

fn encoder(
    cs: OutputColorSpace,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<JxlEncoder<'static, 'static>> {
    let encoder = jpegxl_rs::encoder_builder()
        .color_encoding(jxl_color_encoding(cs))
        .build()
        .map_err(|e| PipelineError::Encode(format!("jxl: {e}")))?;
    Ok(with_exif(encoder, exif))
}

fn with_exif(
    mut encoder: JxlEncoder<'static, 'static>,
    exif: Option<&ExifBlock>,
) -> JxlEncoder<'static, 'static> {
    if let Some(exif) = exif {
        let data = [EXIF_TIFF_OFFSET.as_slice(), &exif.tiff].concat();
        encoder.add_metadata(&Metadata::Exif(&data), false);
    }
    encoder
}

fn pq_encoding() -> ColorEncoding {
    ColorEncoding::Custom(JxlColorEncoding {
        color_space: JxlColorSpace::Rgb,
        white_point: JxlWhitePoint::D65,
        white_point_xy: D65_XY,
        primaries: JxlPrimaries::Rec2100,
        primaries_red_xy: [0.708, 0.292],
        primaries_green_xy: [0.170, 0.797],
        primaries_blue_xy: [0.131, 0.046],
        transfer_function: JxlTransferFunction::PQ,
        gamma: 0.0,
        rendering_intent: JxlRenderingIntent::Perceptual,
    })
}

fn jxl_color_encoding(cs: OutputColorSpace) -> ColorEncoding {
    let transfer = cs.spec().transfer;
    match cs {
        OutputColorSpace::SRgb => ColorEncoding::Srgb,
        OutputColorSpace::DisplayP3 => custom_encoding(
            (JxlWhitePoint::D65, D65_XY),
            JxlPrimaries::P3,
            [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
            transfer,
        ),
        OutputColorSpace::AdobeRgb => custom_encoding(
            (JxlWhitePoint::D65, D65_XY),
            JxlPrimaries::Custom,
            [[0.64, 0.33], [0.21, 0.71], [0.15, 0.06]],
            transfer,
        ),
        OutputColorSpace::ProPhoto => custom_encoding(
            (JxlWhitePoint::Custom, [0.3457, 0.3585]),
            JxlPrimaries::Custom,
            [[0.7347, 0.2653], [0.1596, 0.8404], [0.0366, 0.0001]],
            transfer,
        ),
    }
}

fn custom_encoding(
    (white_point, white_point_xy): (JxlWhitePoint, [f64; 2]),
    primaries: JxlPrimaries,
    [red, green, blue]: [[f64; 2]; 3],
    transfer: Transfer,
) -> ColorEncoding {
    let (transfer_function, gamma) = match transfer {
        Transfer::Srgb => (JxlTransferFunction::SRGB, 0.0),
        Transfer::Gamma(gamma) => (JxlTransferFunction::Gamma, 1.0 / f64::from(gamma)),
    };
    ColorEncoding::Custom(JxlColorEncoding {
        color_space: JxlColorSpace::Rgb,
        white_point,
        white_point_xy,
        primaries,
        primaries_red_xy: red,
        primaries_green_xy: green,
        primaries_blue_xy: blue,
        transfer_function,
        gamma,
        rendering_intent: JxlRenderingIntent::Perceptual,
    })
}

const D65_XY: [f64; 2] = [0.3127, 0.3290];
