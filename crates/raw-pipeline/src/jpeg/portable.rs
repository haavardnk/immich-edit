use jpeg_encoder::{Encoder, ImageBuffer, JpegColorType, SamplingFactor, rgb_to_ycbcr};

use super::gain_map;
use super::segment::tagged;
use crate::PipelineError;
use crate::frame::OutputColorSpace;
use crate::hdr::GainPlane;

pub fn encode_hdr_rgba(
    rgba: &[u8],
    (width, height): (u32, u32),
    space: OutputColorSpace,
    plane: &GainPlane,
    quality: u8,
) -> crate::PipelineResult<Vec<u8>> {
    if (plane.width, plane.height) != (width, height) {
        return Err(PipelineError::Encode(format!(
            "gain map: {}x{} plane for a {width}x{height} image",
            plane.width, plane.height
        )));
    }
    let primary = encode(rgba, width, height, 4, quality)?;
    let primary = tagged(&primary, None, space.icc_profile())?;
    gain_map::attach(&primary, plane, i32::from(quality), encode_gray)
}

fn encode_gray(
    gray: &[u8],
    width: u32,
    height: u32,
    quality: i32,
) -> crate::PipelineResult<Vec<u8>> {
    encode(gray, width, height, 1, quality.clamp(1, 100) as u8)
}

struct Pixels<'a> {
    data: &'a [u8],
    width: u16,
    height: u16,
    channels: usize,
}

impl ImageBuffer for Pixels<'_> {
    fn get_jpeg_color_type(&self) -> JpegColorType {
        if self.channels == 1 {
            JpegColorType::Luma
        } else {
            JpegColorType::Ycbcr
        }
    }

    fn width(&self) -> u16 {
        self.width
    }

    fn height(&self) -> u16 {
        self.height
    }

    fn fill_buffers(&self, y: u16, buffers: &mut [Vec<u8>; 4]) {
        let row = usize::from(self.width) * self.channels;
        let start = usize::from(y) * row;
        let line = &self.data[start..start + row];
        if self.channels == 1 {
            buffers[0].extend_from_slice(line);
            return;
        }
        for pixel in line.chunks_exact(self.channels) {
            let (luma, cb, cr) = rgb_to_ycbcr(pixel[0], pixel[1], pixel[2]);
            buffers[0].push(luma);
            buffers[1].push(cb);
            buffers[2].push(cr);
        }
    }
}

fn encode(
    data: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    quality: u8,
) -> crate::PipelineResult<Vec<u8>> {
    let err = |e: &dyn std::fmt::Display| PipelineError::Encode(format!("jpeg: {e}"));
    let (Ok(w), Ok(h)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err(err(&format_args!("{width}x{height} exceeds the format")));
    };
    let needed = usize::from(w) * usize::from(h) * channels;
    if data.len() < needed {
        return Err(err(&format_args!(
            "{} bytes for a {width}x{height} image of {channels} channels",
            data.len()
        )));
    }
    let pixels = Pixels {
        data,
        width: w,
        height: h,
        channels,
    };
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(SamplingFactor::R_4_4_4);
    encoder.encode_image(pixels).map_err(|e| err(&e))?;
    Ok(out)
}
