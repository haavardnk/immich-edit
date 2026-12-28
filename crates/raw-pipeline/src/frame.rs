use crate::geom::dng_warp::EmbeddedLens;
use crate::hdr::SourceHdr;
use std::sync::atomic::{AtomicU64, Ordering};

pub type OrientFlips = (bool, bool, bool);

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct FrameId(u64);

impl FrameId {
    pub fn fresh() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

pub(crate) const MAX_BASELINE_EV: f32 = 5.0;

#[derive(Debug, Clone, PartialEq)]
pub struct FrameMeta {
    pub width: usize,
    pub height: usize,
    pub wb_coeffs: [f32; 4],
    pub xyz_to_cam: [[f32; 3]; 4],
    pub color_matrices: Vec<(f32, [[f32; 3]; 4])>,
    pub orientation: OrientFlips,
    pub is_raw: bool,
    pub capture_sigma: Option<f32>,
    pub baseline_ev: f32,
    pub model: String,
    pub source_hdr: Option<crate::hdr::SourceHdr>,
}

impl FrameMeta {
    pub fn is_scene_linear(&self) -> bool {
        self.is_raw
            || self
                .source_hdr
                .as_ref()
                .is_some_and(SourceHdr::is_scene_linear)
    }
}

pub struct RawFrame {
    pub meta: FrameMeta,
    pub cfa_pattern: String,
    pub bps: usize,
    pub data: Vec<f32>,
    pub cpp: usize,
    #[cfg(feature = "native")]
    pub exif: Option<crate::metadata::Tags>,
    pub embedded_lens: EmbeddedLens,
    pub id: FrameId,
}

pub struct RenderOptions {
    pub max_edge: u32,
    pub enlarge: bool,
    pub output_sharpen: Option<OutputSharpen>,
    pub watermark: Option<Watermark>,
    pub quality: bool,
    pub roi: Option<crate::edits::CropRect>,
    pub output: OutputFormat,
    pub output_color_space: OutputColorSpace,
    pub proof_color_space: Option<OutputColorSpace>,
    pub preview_mode: PreviewMode,
    pub gamut_warn: bool,
    pub clip_warn: bool,
    pub histogram: bool,
    pub scopes: bool,
    pub hdr: bool,
    pub hdr_range: bool,
    pub rasters: crate::mask_raster::RasterMap,
    pub luts: crate::lut::LutMap,
    pub dcp: Option<std::sync::Arc<crate::dcp::DcpProfile>>,
    pub denoise: Option<std::sync::Arc<crate::ai_denoise::DenoisePlane>>,
    #[cfg(feature = "native")]
    pub metadata: Option<crate::metadata::ExportMetadata>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharpenMedia {
    Screen,
    Matte { ppi: u32 },
    Glossy { ppi: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharpenLevel {
    Low,
    Standard,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputSharpen {
    pub media: SharpenMedia,
    pub level: SharpenLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkAnchor {
    pub x: Align,
    pub y: Align,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Watermark {
    pub image: std::sync::Arc<WatermarkImage>,
    pub size: f32,
    pub opacity: f32,
    pub anchor: WatermarkAnchor,
    pub inset: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewMode {
    #[default]
    None,
    SharpenMask,
    SharpenRadius,
    SharpenDetail,
    MaskWeight {
        layer_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputColorSpace {
    #[default]
    SRgb,
    DisplayP3,
    AdobeRgb,
    ProPhoto,
}

impl OutputColorSpace {
    pub fn icc_profile(&self) -> &'static [u8] {
        match self {
            Self::SRgb => crate::icc::SRGB_ICC,
            Self::DisplayP3 => crate::icc::DISPLAY_P3_ICC,
            Self::AdobeRgb => crate::icc::ADOBE_RGB_ICC,
            Self::ProPhoto => crate::icc::PROPHOTO_ICC,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitDepth {
    Eight,
    Sixteen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngCompression {
    Fast,
    Default,
    Best,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiffCompression {
    None,
    Lzw,
    Deflate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JpegSubsampling {
    Chroma420,
    Chroma444,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutputFormat {
    Jpeg {
        quality: u8,
        subsampling: JpegSubsampling,
    },
    Png {
        bit_depth: BitDepth,
        compression: PngCompression,
    },
    Webp {
        quality: u8,
        lossless: bool,
    },
    Avif {
        quality: u8,
    },
    Heic {
        quality: u8,
    },
    Tiff {
        bit_depth: BitDepth,
        compression: TiffCompression,
    },
    Jxl {
        bit_depth: BitDepth,
    },
    Rgb8,
}

impl OutputFormat {
    pub fn content_type(&self) -> &'static str {
        match self {
            Self::Jpeg { .. } => "image/jpeg",
            Self::Png { .. } => "image/png",
            Self::Webp { .. } => "image/webp",
            Self::Avif { .. } => "image/avif",
            Self::Heic { .. } => "image/heic",
            Self::Tiff { .. } => "image/tiff",
            Self::Jxl { .. } => "image/jxl",
            Self::Rgb8 => "application/octet-stream",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::Jpeg { .. } => "jpg",
            Self::Png { .. } => "png",
            Self::Webp { .. } => "webp",
            Self::Avif { .. } => "avif",
            Self::Heic { .. } => "heic",
            Self::Tiff { .. } => "tif",
            Self::Jxl { .. } => "jxl",
            Self::Rgb8 => "rgb",
        }
    }

    pub fn carries_gain_map(&self) -> bool {
        matches!(self, Self::Jpeg { .. })
    }

    pub fn carries_pq(&self) -> bool {
        matches!(
            self,
            Self::Avif { .. } | Self::Heic { .. } | Self::Jxl { .. }
        )
    }

    pub fn carries_hdr(&self) -> bool {
        self.carries_gain_map() || self.carries_pq()
    }

    pub fn bit_depth(&self) -> BitDepth {
        match self {
            Self::Jpeg { .. }
            | Self::Webp { .. }
            | Self::Avif { .. }
            | Self::Heic { .. }
            | Self::Rgb8 => BitDepth::Eight,
            Self::Png { bit_depth, .. }
            | Self::Tiff { bit_depth, .. }
            | Self::Jxl { bit_depth } => *bit_depth,
        }
    }
}

impl RenderOptions {
    pub fn finish_color_space(&self) -> OutputColorSpace {
        self.proof_color_space.unwrap_or(self.output_color_space)
    }
}

impl RenderOptions {
    pub fn display_bit_depth(&self) -> BitDepth {
        if self.hdr && self.output.carries_pq() {
            BitDepth::Sixteen
        } else {
            self.output.bit_depth()
        }
    }

    pub fn writes_pq(&self, gain: Option<&crate::hdr::GainPlane>) -> bool {
        gain.is_some() && self.output.carries_pq()
    }

    pub fn exif_srgb(&self, gain: Option<&crate::hdr::GainPlane>) -> bool {
        self.output_color_space == OutputColorSpace::SRgb && !self.writes_pq(gain)
    }
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            max_edge: 4096,
            enlarge: false,
            output_sharpen: None,
            watermark: None,
            quality: false,
            roi: None,
            output: OutputFormat::Jpeg {
                quality: 85,
                subsampling: JpegSubsampling::Chroma420,
            },
            output_color_space: OutputColorSpace::SRgb,
            proof_color_space: None,
            preview_mode: PreviewMode::None,
            gamut_warn: false,
            clip_warn: false,
            histogram: false,
            scopes: false,
            hdr: false,
            hdr_range: false,
            rasters: crate::mask_raster::empty_rasters(),
            luts: crate::lut::empty_luts(),
            dcp: None,
            denoise: None,
            #[cfg(feature = "native")]
            metadata: None,
        }
    }
}

pub struct RenderedImage {
    pub bytes: Vec<u8>,
    pub histogram: Option<crate::histogram::Histogram>,
    pub linear_histogram: Option<crate::histogram::Histogram>,
    pub scopes: Option<crate::scopes::ScopeGrids>,
    pub hdr_gain: Option<crate::hdr::GainPlane>,
    pub hdr_histogram: Option<crate::hdr::HdrHistogram>,
    pub width: u32,
    pub height: u32,
    pub source_w: u32,
    pub source_h: u32,
    pub renderer: String,
    pub is_raw: bool,
    pub source_hdr: Option<crate::hdr::SourceHdrInfo>,
    pub timings: Vec<crate::timing::StageTiming>,
    pub tiling: crate::tile::TilingReport,
    pub metadata_warnings: Vec<String>,
}

#[derive(Clone, Copy)]
pub enum Pixels<'a> {
    Rgb8(&'a [u8]),
    Rgba8(&'a [u8]),
    Rgb16(&'a [u16]),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_pq_output_renders_sixteen_bits_and_stamps_no_srgb() {
        let gain = crate::hdr::GainPlane {
            width: 1,
            height: 1,
            log2: vec![half::f16::ZERO],
            headroom_stops: 2.0,
        };
        let opts = |hdr, output| RenderOptions {
            hdr,
            output,
            ..Default::default()
        };
        let avif = OutputFormat::Avif { quality: 60 };
        let jpeg = OutputFormat::Jpeg {
            quality: 90,
            subsampling: JpegSubsampling::Chroma420,
        };
        assert_eq!(opts(true, avif).display_bit_depth(), BitDepth::Sixteen);
        assert_eq!(opts(false, avif).display_bit_depth(), BitDepth::Eight);
        assert_eq!(opts(true, jpeg).display_bit_depth(), BitDepth::Eight);
        assert!(!opts(true, avif).exif_srgb(Some(&gain)));
        assert!(opts(true, avif).exif_srgb(None));
        assert!(opts(true, jpeg).exif_srgb(Some(&gain)));
    }
}
