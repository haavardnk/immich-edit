mod bad_pixels;
mod bitmap;
mod calibration;
mod dng;
mod highlights;
mod mosaic;
mod raw;

#[cfg(test)]
mod tests;

use crate::PipelineError;
use crate::admission::over_budget;
use crate::frame::RawFrame;
use crate::metadata::Tags;
pub use bitmap::{HdrProbe, probe_hdr};
use bitmap::{decode_image, is_video_container, sniff_format};
use dng::DngCorrections;
use raw::{develop_raw, frame_bytes};
use rawler::decoders::{Decoder, RawDecodeParams, WellKnownIFD};
use rawler::rawsource::RawSource;
use rawler::tags::TiffCommonTag;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(fuzzing)]
pub use bitmap::fuzz_hdr_metadata;
#[cfg(fuzzing)]
pub use dng::fuzz_opcodes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Develop {
    Fast,
    Quality,
}

pub fn decode(data: &[u8]) -> crate::PipelineResult<RawFrame> {
    decode_within(data, Develop::Fast, None)
}

pub fn decode_quality(data: &[u8]) -> crate::PipelineResult<RawFrame> {
    decode_within(data, Develop::Quality, None)
}

pub fn decode_within(
    data: &[u8],
    develop: Develop,
    budget: Option<u64>,
) -> crate::PipelineResult<RawFrame> {
    if is_video_container(data) {
        return Err(PipelineError::Unsupported(
            "video files are not supported".into(),
        ));
    }
    let exif = crate::metadata::read(data);
    let source = RawSource::new_from_slice(data);
    let supported = rawler::get_decoder(&source)
        .and_then(|decoder| decoder.check_supported().map(|()| decoder));
    let decoder = match supported {
        Ok(decoder) => decoder,
        Err(err) => {
            return decode_image(data, exif, budget).map_err(|image_err| match image_err {
                PipelineError::OverBudget(_) => image_err,
                _ => PipelineError::Unsupported(format!(
                    "RAW format not supported by rawler ({}): {err}; image decode: {image_err}",
                    format_hint(data)
                )),
            });
        }
    };
    let params = RawDecodeParams::default();
    catch_unwind(AssertUnwindSafe(|| {
        admit_frame(declared_bytes(decoder.as_ref(), &source, &params), budget)?;
        let raw_image = decoder
            .raw_image(&source, &params, false)
            .map_err(|e| PipelineError::Decode(format!("rawler: {e}")))?;
        admit_frame(frame_bytes(&raw_image, develop), budget)?;
        let fallback = catch_unwind(AssertUnwindSafe(|| decoder.raw_metadata(&source, &params)))
            .ok()
            .and_then(Result::ok)
            .map(|meta| {
                crate::metadata::exif::from_raw_metadata(&meta, &raw_image.make, &raw_image.model)
            });
        let exif = Tags::merge(exif, fallback);
        let corrections = DngCorrections::of(&raw_image);
        develop_raw(raw_image, exif, &corrections, develop)
    }))
    .unwrap_or_else(|_| {
        Err(PipelineError::Unsupported(format!(
            "rawler panicked decoding ({})",
            format_hint(data)
        )))
    })
}

fn declared_bytes(decoder: &dyn Decoder, source: &RawSource, params: &RawDecodeParams) -> u64 {
    let Ok(Some(ifd)) = decoder.ifd(source, params, WellKnownIFD::Raw) else {
        return 0;
    };
    let side = |tag: TiffCommonTag| ifd.get_entry(tag).map_or(0, |entry| entry.force_u64(0));
    side(TiffCommonTag::ImageWidth)
        .saturating_mul(side(TiffCommonTag::ImageLength))
        .saturating_mul(size_of::<u16>() as u64)
}

fn admit_frame(bytes: u64, budget: Option<u64>) -> crate::PipelineResult<()> {
    match budget {
        Some(budget) if bytes > budget => {
            Err(over_budget("decoding this photo", bytes, "memory", budget))
        }
        _ => Ok(()),
    }
}

fn format_hint(data: &[u8]) -> String {
    match sniff_format(data) {
        Some(f) => format!("{f:?}"),
        None => {
            let head: Vec<String> = data.iter().take(4).map(|b| format!("{b:02X}")).collect();
            if head.is_empty() {
                "empty".into()
            } else {
                format!("magic {}", head.join(" "))
            }
        }
    }
}
