use super::channels::{gray8_to_rgb8, rgba8_to_rgb8, rgba16_to_rgb16};
use super::{Admit, Bitmap};
use crate::PipelineError;

pub(super) fn decode_tiff(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    use tiff::decoder::DecodingResult;
    let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(data))
        .map_err(|e| PipelineError::Decode(format!("tiff: {e}")))?;
    let (w, h) = decoder
        .dimensions()
        .map_err(|e| PipelineError::Decode(format!("tiff dims: {e}")))?;
    let width = w as usize;
    let height = h as usize;
    admit(width, height)?;
    let colortype = decoder
        .colortype()
        .map_err(|e| PipelineError::Decode(format!("tiff colortype: {e}")))?;
    let result = decoder
        .read_image()
        .map_err(|e| PipelineError::Decode(format!("tiff read: {e}")))?;
    match (colortype, result) {
        (tiff::ColorType::RGB(8), DecodingResult::U8(v)) => Ok(Bitmap::rgb8(v, width, height)),
        (tiff::ColorType::RGBA(8), DecodingResult::U8(v)) => {
            Ok(Bitmap::rgb8(rgba8_to_rgb8(&v), width, height))
        }
        (tiff::ColorType::RGB(16), DecodingResult::U16(v)) => Ok(Bitmap::rgb16(v, width, height)),
        (tiff::ColorType::RGBA(16), DecodingResult::U16(v)) => {
            Ok(Bitmap::rgb16(rgba16_to_rgb16(&v), width, height))
        }
        (tiff::ColorType::Gray(8), DecodingResult::U8(v)) => {
            Ok(Bitmap::rgb8(gray8_to_rgb8(&v), width, height))
        }
        (tiff::ColorType::Gray(16), DecodingResult::U16(v)) => {
            let rgb: Vec<u16> = v.iter().flat_map(|&g| [g, g, g]).collect();
            Ok(Bitmap::rgb16(rgb, width, height))
        }
        (ct, _) => Err(PipelineError::Unsupported(format!(
            "tiff: unsupported colortype {ct:?}"
        ))),
    }
}
