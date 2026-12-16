use web_time::Instant;

use super::range::{hdr_histogram, paint};
use super::{GainPlane, HdrHistogram};
use crate::frame::{Pixels, RenderOptions};
use crate::jpeg::portable::encode_hdr_rgba;
use crate::timing::{self, StageTiming};

pub const BROWSER_JPEG_QUALITY: u8 = 90;

pub enum BrowserImage {
    Rgba(Vec<u8>),
    Jpeg(Vec<u8>),
}

pub struct BrowserFrame {
    pub image: BrowserImage,
    pub hdr_histogram: Option<HdrHistogram>,
    pub timing: Option<StageTiming>,
}

pub fn browser_frame(
    rgba: Vec<u8>,
    dims: (u32, u32),
    gain: Option<&GainPlane>,
    opts: &RenderOptions,
) -> crate::PipelineResult<BrowserFrame> {
    let Some(plane) = gain else {
        return Ok(BrowserFrame {
            image: BrowserImage::Rgba(rgba),
            hdr_histogram: None,
            timing: None,
        });
    };
    let space = opts.output_color_space;
    let transfer = space.spec().transfer;
    let hdr_histogram = opts
        .histogram
        .then(|| hdr_histogram(Pixels::Rgba8(&rgba), transfer, plane));
    let started = Instant::now();
    let image = if opts.hdr_range {
        let rgb = paint(Pixels::Rgba8(&rgba), transfer, plane);
        BrowserImage::Rgba(
            rgb.as_chunks::<3>()
                .0
                .iter()
                .flat_map(|&[r, g, b]| [r, g, b, 255])
                .collect(),
        )
    } else {
        BrowserImage::Jpeg(encode_hdr_rgba(
            &rgba,
            dims,
            space,
            plane,
            BROWSER_JPEG_QUALITY,
        )?)
    };
    Ok(BrowserFrame {
        image,
        hdr_histogram,
        timing: Some(StageTiming {
            stage: timing::ENCODE,
            wall: started.elapsed(),
            gpu: None,
        }),
    })
}

#[cfg(test)]
mod tests;
