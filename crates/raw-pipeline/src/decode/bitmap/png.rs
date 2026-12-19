use super::channels::{be_bytes_to_u16, gray8_to_rgb8, rgba8_to_rgb8, rgba16_to_rgb16};
use super::{Admit, Bitmap};
use crate::PipelineError;

pub(super) fn decode_png(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder
        .read_info()
        .map_err(|e| PipelineError::Decode(format!("png: {e}")))?;
    let info = reader.info().clone();
    admit(info.width as usize, info.height as usize)?;
    let (color_type, bit_depth) = reader.output_color_type();
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|e| PipelineError::Decode(format!("png: {e}")))?;
    let width = info.width as usize;
    let height = info.height as usize;
    let bytes = &buf[..frame.buffer_size()];
    match (color_type, bit_depth) {
        (png::ColorType::Rgb, png::BitDepth::Eight) => {
            Ok(Bitmap::rgb8(bytes.to_vec(), width, height))
        }
        (png::ColorType::Rgba, png::BitDepth::Eight) => {
            let rgb = rgba8_to_rgb8(bytes);
            Ok(Bitmap::rgb8(rgb, width, height))
        }
        (png::ColorType::Rgb, png::BitDepth::Sixteen) => {
            let rgb = be_bytes_to_u16(bytes);
            Ok(Bitmap::rgb16(rgb, width, height))
        }
        (png::ColorType::Rgba, png::BitDepth::Sixteen) => {
            let rgba = be_bytes_to_u16(bytes);
            let rgb = rgba16_to_rgb16(&rgba);
            Ok(Bitmap::rgb16(rgb, width, height))
        }
        (png::ColorType::Grayscale, png::BitDepth::Eight) => {
            let rgb = gray8_to_rgb8(bytes);
            Ok(Bitmap::rgb8(rgb, width, height))
        }
        (png::ColorType::Grayscale, png::BitDepth::Sixteen) => {
            let g = be_bytes_to_u16(bytes);
            let rgb: Vec<u16> = g.iter().flat_map(|&v| [v, v, v]).collect();
            Ok(Bitmap::rgb16(rgb, width, height))
        }
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Eight) => {
            let rgb: Vec<u8> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0]])
                .collect();
            Ok(Bitmap::rgb8(rgb, width, height))
        }
        (png::ColorType::GrayscaleAlpha, png::BitDepth::Sixteen) => {
            let ga = be_bytes_to_u16(bytes);
            let rgb: Vec<u16> = ga
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0]])
                .collect();
            Ok(Bitmap::rgb16(rgb, width, height))
        }
        (ct, bd) => Err(PipelineError::Unsupported(format!(
            "png: unsupported color {ct:?} depth {bd:?}"
        ))),
    }
}
