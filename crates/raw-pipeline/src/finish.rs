use fast_image_resize::images::Image;
use fast_image_resize::{FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};

use crate::encode::gain_map::attach_to_output;
use crate::encode::pq::encode_pq;
use crate::encode::{encode_from_rgb8, encode_from_rgb16, encode_from_rgba8};
use crate::frame::RenderOptions;
use crate::hdr::GainPlane;
use crate::metadata::exif::ExifBlock;

mod gain;
mod sharpen;
mod watermark;
pub(crate) mod working_set;

pub use watermark::{WATERMARK_MAX_EDGE, WATERMARK_MAX_SOURCE_BYTES, decode_watermark};

pub enum FinalPixels {
    Rgb8(Vec<u8>),
    Rgb16(Vec<u16>),
}

pub struct FinalImage {
    pub pixels: FinalPixels,
    pub width: u32,
    pub height: u32,
}

pub fn scale_to_edge(w: u32, h: u32, edge: u32) -> (u32, u32) {
    let scale = f64::from(edge) / f64::from(w.max(h).max(1));
    let nw = (f64::from(w) * scale).round() as u32;
    let nh = (f64::from(h) * scale).round() as u32;
    (nw.max(1), nh.max(1))
}

fn enlarged_dims(w: u32, h: u32, opts: &RenderOptions) -> Option<(u32, u32)> {
    (opts.enlarge && w.max(h) < opts.max_edge).then(|| scale_to_edge(w, h, opts.max_edge))
}

pub fn has_final_stage(w: u32, h: u32, opts: &RenderOptions) -> bool {
    enlarged_dims(w, h, opts).is_some() || opts.output_sharpen.is_some() || opts.watermark.is_some()
}

fn resize(src: Vec<u8>, w: u32, h: u32, dims: (u32, u32), pixel: PixelType) -> Option<Vec<u8>> {
    let src_image = Image::from_vec_u8(w, h, src, pixel).ok()?;
    let mut dst_image = Image::new(dims.0, dims.1, pixel);
    Resizer::new()
        .resize(
            &src_image,
            &mut dst_image,
            Some(&ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3))),
        )
        .ok()?;
    Some(dst_image.into_vec())
}

fn enlarge(image: FinalImage, dims: (u32, u32)) -> crate::PipelineResult<FinalImage> {
    let failed =
        || crate::PipelineError::Render(format!("enlarge to {}x{} failed", dims.0, dims.1));
    let pixels = match image.pixels {
        FinalPixels::Rgb8(rgb) => FinalPixels::Rgb8(
            resize(rgb, image.width, image.height, dims, PixelType::U8x3).ok_or_else(failed)?,
        ),
        FinalPixels::Rgb16(rgb) => {
            let bytes = bytemuck::cast_slice::<u16, u8>(&rgb).to_vec();
            let out = resize(bytes, image.width, image.height, dims, PixelType::U16x3)
                .ok_or_else(failed)?;
            FinalPixels::Rgb16(
                out.as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_ne_bytes([b[0], b[1]]))
                    .collect(),
            )
        }
    };
    Ok(FinalImage {
        pixels,
        width: dims.0,
        height: dims.1,
    })
}

pub fn final_stage(
    image: FinalImage,
    gain: Option<GainPlane>,
    opts: &RenderOptions,
) -> crate::PipelineResult<(FinalImage, Option<GainPlane>)> {
    let (mut image, mut gain) = match enlarged_dims(image.width, image.height, opts) {
        Some(dims) => (
            enlarge(image, dims)?,
            gain.map(|plane| gain::enlarge(plane, dims)).transpose()?,
        ),
        None => (image, gain),
    };
    if let Some(output_sharpen) = opts.output_sharpen {
        sharpen::sharpen(&mut image, output_sharpen);
    }
    if let Some(mark) = &opts.watermark {
        watermark::composite(&mut image, gain.as_mut(), mark, opts.output_color_space)?;
    }
    Ok((image, gain))
}

#[derive(Clone, Copy)]
pub enum Pixels<'a> {
    Rgb8(&'a [u8]),
    Rgba8(&'a [u8]),
    Rgb16(&'a [u16]),
}

impl<'a> Pixels<'a> {
    fn rgb16(self) -> std::borrow::Cow<'a, [u16]> {
        match self {
            Self::Rgb16(rgb) => rgb.into(),
            Self::Rgb8(rgb) => rgb.iter().map(|&v| u16::from(v) * 257).collect(),
            Self::Rgba8(rgba) => rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| [px[0], px[1], px[2]].map(|v| u16::from(v) * 257))
                .collect(),
        }
    }
}

pub fn encode_pixels(
    pixels: Pixels<'_>,
    size: (u32, u32),
    opts: &RenderOptions,
    exif: Option<&ExifBlock>,
    gain: Option<&GainPlane>,
) -> crate::PipelineResult<Vec<u8>> {
    let (width, height) = size;
    let (output, space) = (&opts.output, opts.output_color_space);
    if let Some(gain) = gain.filter(|_| opts.hdr_range) {
        let painted = crate::hdr::range::paint(pixels, space.spec().transfer, gain);
        return encode_from_rgb8(&painted, width, height, output, space, exif);
    }
    if let Some(gain) = gain.filter(|_| output.carries_pq()) {
        return encode_pq(&pixels.rgb16(), size, output, space, exif, gain);
    }
    let bytes = match pixels {
        Pixels::Rgb8(rgb) => encode_from_rgb8(rgb, width, height, output, space, exif),
        Pixels::Rgba8(rgba) => encode_from_rgba8(rgba, width, height, output, space, exif),
        Pixels::Rgb16(rgb) => encode_from_rgb16(rgb, width, height, output, space, exif),
    }?;
    attach_to_output(bytes, size, output, gain)
}

pub fn encode(
    image: &FinalImage,
    opts: &RenderOptions,
    exif: Option<&ExifBlock>,
    gain: Option<&GainPlane>,
) -> crate::PipelineResult<Vec<u8>> {
    let pixels = match &image.pixels {
        FinalPixels::Rgb8(rgb) => Pixels::Rgb8(rgb),
        FinalPixels::Rgb16(rgb) => Pixels::Rgb16(rgb),
    };
    encode_pixels(pixels, (image.width, image.height), opts, exif, gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(max_edge: u32, enlarge: bool) -> RenderOptions {
        RenderOptions {
            max_edge,
            enlarge,
            ..Default::default()
        }
    }

    fn gradient(w: u32, h: u32) -> FinalImage {
        let rgb = (0..w * h)
            .flat_map(|i| {
                let v = ((i % w) * 255 / (w - 1)) as u8;
                [v, v, v]
            })
            .collect();
        FinalImage {
            pixels: FinalPixels::Rgb8(rgb),
            width: w,
            height: h,
        }
    }

    #[test]
    fn enlarges_to_the_long_edge_keeping_the_aspect() {
        let (out, _) = final_stage(gradient(40, 30), None, &opts(100, true)).unwrap();
        assert_eq!((out.width, out.height), (100, 75));
        let FinalPixels::Rgb8(rgb) = out.pixels else {
            panic!("expected rgb8");
        };
        assert_eq!(rgb.len(), 100 * 75 * 3);
        assert!(rgb[0] < 10 && rgb[99 * 3] > 245);
    }

    #[test]
    fn enlarges_sixteen_bit_output() {
        let image = FinalImage {
            pixels: FinalPixels::Rgb16(vec![1000; 20 * 10 * 3]),
            width: 20,
            height: 10,
        };
        let (out, _) = final_stage(image, None, &opts(40, true)).unwrap();
        let FinalPixels::Rgb16(rgb) = out.pixels else {
            panic!("expected rgb16");
        };
        assert_eq!((out.width, out.height, rgb.len()), (40, 20, 40 * 20 * 3));
        assert!(rgb.iter().all(|&v| v.abs_diff(1000) <= 1));
    }

    #[test]
    fn leaves_the_image_alone_without_enlarge_or_when_already_large() {
        for options in [opts(100, false), opts(40, true), opts(30, true)] {
            assert!(!has_final_stage(40, 30, &options));
            let (out, _) = final_stage(gradient(40, 30), None, &options).unwrap();
            assert_eq!((out.width, out.height), (40, 30));
        }
    }

    #[test]
    fn scale_to_edge_rounds_and_never_collapses() {
        assert_eq!(scale_to_edge(3000, 2000, 6000), (6000, 4000));
        assert_eq!(scale_to_edge(2000, 3000, 4500), (3000, 4500));
        assert_eq!(scale_to_edge(10000, 1, 100), (100, 1));
    }
}
