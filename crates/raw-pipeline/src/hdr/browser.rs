use web_time::Instant;

use super::range::{hdr_histogram, paint};
use super::{GainPlane, HdrHistogram};
use crate::frame::{Pixels, RenderOptions};
use crate::jpeg::portable::encode_hdr_rgba;
use crate::scopes::ScopeGrids;
use crate::timing::{self, StageTiming};

pub const BROWSER_JPEG_QUALITY: u8 = 90;

pub enum BrowserImage {
    Rgba(Vec<u8>),
    Jpeg(Vec<u8>),
}

pub struct BrowserFrame {
    pub image: BrowserImage,
    pub hdr_histogram: Option<HdrHistogram>,
    pub scopes: Option<ScopeGrids>,
    pub timings: Vec<StageTiming>,
}

fn timed<T>(stage: &'static str, timings: &mut Vec<StageTiming>, run: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = run();
    timings.push(StageTiming {
        stage,
        wall: started.elapsed(),
        gpu: None,
    });
    out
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
            scopes: None,
            timings: Vec::new(),
        });
    };
    let space = opts.output_color_space;
    let transfer = space.spec().transfer;
    let hdr_histogram = opts
        .histogram
        .then(|| hdr_histogram(Pixels::Rgba8(&rgba), transfer, plane));
    let mut timings = Vec::new();
    let scopes = opts.scopes.then(|| {
        timed(timing::SCOPES, &mut timings, || {
            ScopeGrids::with_hdr(
                Pixels::Rgba8(&rgba),
                (dims.0 as usize, dims.1 as usize),
                transfer,
                plane,
            )
        })
    });
    let image = timed(
        timing::ENCODE,
        &mut timings,
        || -> crate::PipelineResult<_> {
            Ok(if opts.hdr_range {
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
            })
        },
    )?;
    Ok(BrowserFrame {
        image,
        hdr_histogram,
        scopes,
        timings,
    })
}

#[cfg(test)]
mod tests;
