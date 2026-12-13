use rayon::prelude::*;

use super::format_hint;
use crate::PipelineError;
use crate::frame::{FrameId, FrameMeta, RawFrame};
use crate::math::srgb_to_linear;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InputFormat {
    Jpeg,
    Png,
    Tiff,
    Webp,
    Heif,
    Jxl,
    Gif,
    Bmp,
}

pub(super) fn is_video_container(data: &[u8]) -> bool {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        return matches!(
            &data[8..12],
            b"isom"
                | b"iso2"
                | b"iso3"
                | b"iso4"
                | b"iso5"
                | b"iso6"
                | b"mp41"
                | b"mp42"
                | b"M4V "
                | b"M4VH"
                | b"M4VP"
                | b"qt  "
                | b"3gp4"
                | b"3gp5"
                | b"3gp6"
                | b"3gp7"
                | b"3gp8"
                | b"3gp9"
                | b"3g2a"
                | b"3g2b"
                | b"3g2c"
                | b"avc1"
                | b"mmp4"
                | b"MSNV"
                | b"f4v "
        );
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return true;
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"AVI " {
        return true;
    }
    if data.len() >= 4 && &data[0..4] == b"FLV\x01" {
        return true;
    }
    if data.starts_with(&[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11]) {
        return true;
    }
    if data.len() >= 4 && &data[0..4] == b"OggS" {
        return true;
    }
    data.starts_with(&[0x00, 0x00, 0x01, 0xBA])
}

pub(super) fn sniff_format(data: &[u8]) -> Option<InputFormat> {
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        return Some(InputFormat::Jpeg);
    }
    if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(InputFormat::Png);
    }
    if data.len() >= 4 && (&data[0..4] == b"II*\0" || &data[0..4] == b"MM\0*") {
        return Some(InputFormat::Tiff);
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some(InputFormat::Webp);
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let brand = &data[8..12];
        if matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"avif" | b"avis"
        ) {
            return Some(InputFormat::Heif);
        }
    }
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0x0A {
        return Some(InputFormat::Jxl);
    }
    if data.len() >= 12 && &data[0..12] == b"\0\0\0\x0CJXL \r\n\x87\n" {
        return Some(InputFormat::Jxl);
    }
    if data.len() >= 6 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        return Some(InputFormat::Gif);
    }
    if data.len() >= 2 && &data[0..2] == b"BM" {
        return Some(InputFormat::Bmp);
    }
    None
}

enum Pixels {
    Rgb8(Vec<u8>),
    Rgb16(Vec<u16>),
}

pub(super) struct Bitmap {
    pixels: Pixels,
    width: usize,
    height: usize,
    oriented: bool,
}

impl Bitmap {
    pub(super) fn rgb8(rgb: Vec<u8>, width: usize, height: usize) -> Self {
        Self {
            pixels: Pixels::Rgb8(rgb),
            width,
            height,
            oriented: false,
        }
    }

    fn rgb16(rgb: Vec<u16>, width: usize, height: usize) -> Self {
        Self {
            pixels: Pixels::Rgb16(rgb),
            width,
            height,
            oriented: false,
        }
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
                model: String::new(),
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
        Some(InputFormat::Heif) => decode_heif(data, &admit),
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

#[inline(always)]
fn dither_tpdf(i: u32) -> f32 {
    let mut h = i.wrapping_mul(0x8da6_b343);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    let low = (h & 0xffff) as f32 / 65535.0;
    let high = (h >> 16) as f32 / 65535.0;
    low - high
}

fn linear_from_rgb8(rgb: &[u8]) -> Vec<f32> {
    rgb.par_iter()
        .enumerate()
        .map(|(i, &v)| srgb_to_linear(((v as f32 + dither_tpdf(i as u32)) / 255.0).clamp(0.0, 1.0)))
        .collect()
}

fn linear_from_rgb16(rgb: &[u16]) -> Vec<f32> {
    rgb.iter()
        .map(|&v| srgb_to_linear(v as f32 / 65535.0))
        .collect()
}

fn identity_xyz_to_cam() -> [[f32; 3]; 4] {
    [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0],
    ]
}

fn decode_jpeg(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    let mut decompressor = turbojpeg::Decompressor::new()
        .map_err(|e| PipelineError::Decode(format!("jpeg init: {e}")))?;
    let header = decompressor
        .read_header(data)
        .map_err(|e| PipelineError::Decode(format!("jpeg header: {e}")))?;
    let width = header.width;
    let height = header.height;
    admit(width, height)?;
    let mut rgb_buf = vec![0u8; width * height * 3];
    let image = turbojpeg::Image {
        pixels: rgb_buf.as_mut_slice(),
        width,
        pitch: width * 3,
        height,
        format: turbojpeg::PixelFormat::RGB,
    };
    decompressor
        .decompress(data, image)
        .map_err(|e| PipelineError::Decode(format!("jpeg decompress: {e}")))?;
    Ok(Bitmap::rgb8(rgb_buf, width, height))
}

fn decode_png(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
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

fn decode_tiff(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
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

fn decode_webp(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    let decoder = webp::Decoder::new(data);
    let webp_image = decoder
        .decode()
        .ok_or_else(|| PipelineError::Decode("webp decode failed".into()))?;
    let width = webp_image.width() as usize;
    let height = webp_image.height() as usize;
    let bytes = webp_image.to_vec();
    let rgb = if webp_image.is_alpha() {
        rgba8_to_rgb8(&bytes)
    } else {
        bytes
    };
    Ok(Bitmap::rgb8(rgb, width, height))
}

fn decode_heif(data: &[u8], admit: Admit) -> crate::PipelineResult<Bitmap> {
    use libheif_rs::{ColorSpace, HeifContext, HeifErrorCode, RgbChroma};
    let lib_heif = crate::libheif::libheif();
    let ctx = HeifContext::read_from_bytes(data)
        .map_err(|e| PipelineError::Decode(format!("heif: {e}")))?;
    let handle = ctx
        .primary_image_handle()
        .map_err(|e| PipelineError::Decode(format!("heif handle: {e}")))?;
    admit(handle.width() as usize, handle.height() as usize)?;
    let image = lib_heif
        .decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)
        .map_err(|e| {
            let hint = match e.code {
                HeifErrorCode::DecoderPluginError
                | HeifErrorCode::PluginLoadingError
                | HeifErrorCode::UnsupportedFileType => {
                    "; codec plugin missing (install libheif-plugin-libde265 for HEIC, libheif-plugin-dav1d for AVIF)"
                }
                _ => "",
            };
            PipelineError::Decode(format!("heif decode: {e}{hint}"))
        })?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let planes = image.planes();
    let plane = planes
        .interleaved
        .ok_or_else(|| PipelineError::Decode("heif: no interleaved plane".into()))?;
    let stride = plane.stride;
    let row_bytes = width * 3;
    let mut rgb = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let off = y * stride;
        rgb.extend_from_slice(&plane.data[off..off + row_bytes]);
    }
    Ok(Bitmap::rgb8(rgb, width, height).oriented())
}

fn decode_jxl(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    use jpegxl_rs::decode::PixelFormat;
    let decoder = jpegxl_rs::decoder_builder()
        .pixel_format(PixelFormat {
            num_channels: 3,
            ..Default::default()
        })
        .build()
        .map_err(|e| PipelineError::Decode(format!("jxl init: {e}")))?;
    let (meta, pixels) = decoder
        .decode_with::<u8>(data)
        .map_err(|e| PipelineError::Decode(format!("jxl decode: {e}")))?;
    let width = meta.width as usize;
    let height = meta.height as usize;
    Ok(Bitmap::rgb8(pixels, width, height).oriented())
}

fn decode_via_image_crate(data: &[u8]) -> crate::PipelineResult<Bitmap> {
    let img =
        image::load_from_memory(data).map_err(|e| PipelineError::Decode(format!("image: {e}")))?;
    let rgb = img.to_rgb8();
    let width = rgb.width() as usize;
    let height = rgb.height() as usize;
    Ok(Bitmap::rgb8(rgb.into_raw(), width, height))
}

fn rgba8_to_rgb8(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for chunk in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&chunk[..3]);
    }
    rgb
}

fn rgba16_to_rgb16(rgba: &[u16]) -> Vec<u16> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for chunk in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&chunk[..3]);
    }
    rgb
}

fn gray8_to_rgb8(g: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(g.len() * 3);
    for &v in g {
        rgb.extend_from_slice(&[v, v, v]);
    }
    rgb
}

fn be_bytes_to_u16(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect()
}
