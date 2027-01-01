mod channels;
mod hdr;
mod heif;
mod jpeg;
mod jxl;
mod png;
mod sniff;
mod tiff;
mod webp;

use super::format_hint;
use crate::PipelineError;
use crate::frame::{FrameId, FrameMeta, RawFrame};
use crate::hdr::SourceHdr;
use channels::{linear_from_rgb8, linear_from_rgb16};
#[cfg(fuzzing)]
pub use hdr::fuzz_hdr_metadata;
pub use hdr::{HdrProbe, probe_hdr};
use heif::decode_heif;
use jpeg::decode_jpeg;
use jxl::decode_jxl;
use png::decode_png;
pub(super) use sniff::{InputFormat, is_video_container, sniff_format};
use tiff::decode_tiff;
use webp::{decode_via_image_crate, decode_webp};

enum Pixels {
    Rgb8(Vec<u8>),
    Rgb16(Vec<u16>),
    Linear(Vec<f32>),
}

pub(super) struct Bitmap {
    pixels: Pixels,
    width: usize,
    height: usize,
    oriented: bool,
    hdr: Option<SourceHdr>,
}

impl Bitmap {
    pub(super) fn rgb8(rgb: Vec<u8>, width: usize, height: usize) -> Self {
        Self {
            pixels: Pixels::Rgb8(rgb),
            width,
            height,
            oriented: false,
            hdr: None,
        }
    }

    fn rgb16(rgb: Vec<u16>, width: usize, height: usize) -> Self {
        Self {
            pixels: Pixels::Rgb16(rgb),
            width,
            height,
            oriented: false,
            hdr: None,
        }
    }

    fn linear(rgb: Vec<f32>, width: usize, height: usize) -> Self {
        Self {
            pixels: Pixels::Linear(rgb),
            width,
            height,
            oriented: false,
            hdr: None,
        }
    }

    fn with_hdr(self, hdr: Option<SourceHdr>) -> Self {
        Self { hdr, ..self }
    }

    fn oriented(self) -> Self {
        Self {
            oriented: true,
            ..self
        }
    }

    pub(super) fn into_frame(self, exif: Option<crate::metadata::Tags>) -> RawFrame {
        let (data, bps) = match self.pixels {
            Pixels::Rgb8(rgb) => (linear_from_rgb8(&rgb), 8),
            Pixels::Rgb16(rgb) => (linear_from_rgb16(&rgb), 16),
            Pixels::Linear(rgb) => (rgb, 16),
        };
        let orientation = exif
            .as_ref()
            .filter(|_| !self.oriented)
            .and_then(crate::metadata::exif::orientation)
            .unwrap_or((false, false, false));
        RawFrame {
            meta: FrameMeta {
                width: self.width,
                height: self.height,
                wb_coeffs: [1.0, 1.0, 1.0, 1.0],
                xyz_to_cam: identity_xyz_to_cam(),
                color_matrices: Vec::new(),
                orientation,
                is_raw: false,
                capture_sigma: None,
                baseline_ev: 0.0,
                model: String::new(),
                source_hdr: self.hdr,
            },
            cfa_pattern: String::new(),
            bps,
            data,
            cpp: 3,
            exif,
            embedded_lens: Default::default(),
            id: FrameId::fresh(),
        }
    }
}

type Admit<'a> = &'a dyn Fn(usize, usize) -> crate::PipelineResult<()>;

fn frame_bytes(width: usize, height: usize) -> u64 {
    (width as u64)
        .saturating_mul(height as u64)
        .saturating_mul(3 * size_of::<f32>() as u64)
}

pub(super) fn decode_image(
    data: &[u8],
    exif: Option<crate::metadata::Tags>,
    budget: Option<u64>,
) -> crate::PipelineResult<RawFrame> {
    let admit =
        |width: usize, height: usize| super::admit_frame(frame_bytes(width, height), budget);
    let bitmap = match sniff_format(data) {
        Some(InputFormat::Jpeg) => decode_jpeg(data, &admit),
        Some(InputFormat::Png) => decode_png(data, &admit),
        Some(InputFormat::Tiff) => decode_tiff(data, &admit),
        Some(InputFormat::Webp) => decode_webp(data),
        Some(InputFormat::Heif) => decode_heif(data, &admit, budget),
        Some(InputFormat::Jxl) => decode_jxl(data),
        Some(InputFormat::Gif | InputFormat::Bmp) => decode_via_image_crate(data),
        None => Err(PipelineError::Unsupported(format!(
            "unknown image format ({})",
            format_hint(data)
        ))),
    }?;
    admit(bitmap.width, bitmap.height)?;
    Ok(bitmap.into_frame(exif))
}

fn identity_xyz_to_cam() -> [[f32; 3]; 4] {
    [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
    ]
}
