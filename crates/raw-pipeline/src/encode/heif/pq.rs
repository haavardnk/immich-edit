use std::ffi::{CStr, c_int, c_void};
use std::ptr;

use libheif_rs::CompressionFormat;
use libheif_sys as lh;

use super::heif_encoder_hint;
use crate::PipelineError;
use crate::libheif::libheif;
use crate::metadata::exif::ExifBlock;

const BITS: u8 = 10;
const NCLX_FULL_RANGE: u8 = 1;
const WRITER_API_VERSION: c_int = 1;
const MAX_ENCODERS: usize = 8;

fn check(err: lh::heif_error, what: &str) -> crate::PipelineResult<()> {
    if err.code == lh::heif_error_code_heif_error_Ok {
        return Ok(());
    }
    let message = if err.message.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(err.message) }
            .to_string_lossy()
            .into_owned()
    };
    Err(PipelineError::Encode(format!("heif {what}: {message}")))
}

struct Context(*mut lh::heif_context);

impl Drop for Context {
    fn drop(&mut self) {
        unsafe { lh::heif_context_free(self.0) }
    }
}

struct Image(*mut lh::heif_image);

impl Drop for Image {
    fn drop(&mut self) {
        unsafe { lh::heif_image_release(self.0) }
    }
}

struct Encoder(*mut lh::heif_encoder);

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe { lh::heif_encoder_release(self.0) }
    }
}

struct Handle(*mut lh::heif_image_handle);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { lh::heif_image_handle_release(self.0) }
    }
}

struct Options(*mut lh::heif_encoding_options);

impl Drop for Options {
    fn drop(&mut self) {
        unsafe { lh::heif_encoding_options_free(self.0) }
    }
}

struct Nclx(*mut lh::heif_color_profile_nclx);

impl Drop for Nclx {
    fn drop(&mut self) {
        unsafe { lh::heif_nclx_color_profile_free(self.0) }
    }
}

fn dimension(v: u32) -> crate::PipelineResult<c_int> {
    c_int::try_from(v).map_err(|_| PipelineError::Encode(format!("heif: {v} px is too large")))
}

fn pq_nclx() -> crate::PipelineResult<Nclx> {
    let nclx = Nclx(unsafe { lh::heif_nclx_color_profile_alloc() });
    if nclx.0.is_null() {
        return Err(PipelineError::Encode("heif: nclx alloc failed".into()));
    }
    unsafe {
        let profile = &mut *nclx.0;
        profile.color_primaries =
            lh::heif_color_primaries_heif_color_primaries_ITU_R_BT_2020_2_and_2100_0;
        profile.transfer_characteristics =
            lh::heif_transfer_characteristics_heif_transfer_characteristic_ITU_R_BT_2100_0_PQ;
        profile.matrix_coefficients =
            lh::heif_matrix_coefficients_heif_matrix_coefficients_ITU_R_BT_2020_2_non_constant_luminance;
        profile.full_range_flag = NCLX_FULL_RANGE;
    }
    Ok(nclx)
}

fn pq_options(nclx: &Nclx) -> crate::PipelineResult<Options> {
    let options = Options(unsafe { lh::heif_encoding_options_alloc() });
    if options.0.is_null() {
        return Err(PipelineError::Encode("heif: options alloc failed".into()));
    }
    unsafe {
        let opts = &mut *options.0;
        opts.output_nclx_profile = nclx.0;
        opts.macOS_compatibility_workaround_no_nclx_profile = 0;
    }
    Ok(options)
}

fn pq_image(pq: &[u16], width: u32, height: u32) -> crate::PipelineResult<Image> {
    let (w, h) = (dimension(width)?, dimension(height)?);
    let mut raw = ptr::null_mut();
    check(
        unsafe {
            lh::heif_image_create(
                w,
                h,
                lh::heif_colorspace_heif_colorspace_RGB,
                lh::heif_chroma_heif_chroma_interleaved_RRGGBB_LE,
                &raw mut raw,
            )
        },
        "image",
    )?;
    let image = Image(raw);
    check(
        unsafe {
            lh::heif_image_add_plane(
                image.0,
                lh::heif_channel_heif_channel_interleaved,
                w,
                h,
                c_int::from(BITS),
            )
        },
        "plane",
    )?;
    let mut stride: c_int = 0;
    let data = unsafe {
        lh::heif_image_get_plane(
            image.0,
            lh::heif_channel_heif_channel_interleaved,
            &raw mut stride,
        )
    };
    if data.is_null() {
        return Err(PipelineError::Encode("heif: no interleaved plane".into()));
    }
    let row_bytes = width as usize * 6;
    let stride = usize::try_from(stride).unwrap_or(0);
    if stride < row_bytes {
        return Err(PipelineError::Encode("heif: plane stride too small".into()));
    }
    let plane = unsafe { std::slice::from_raw_parts_mut(data, stride * height as usize) };
    let (shift, max) = (16 - BITS, (1u32 << BITS) - 1);
    plane
        .chunks_exact_mut(stride)
        .zip(pq.chunks_exact(width as usize * 3))
        .for_each(|(dst, src)| {
            dst[..row_bytes]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(src)
                .for_each(|(d, &v)| {
                    let sample = ((u32::from(v) + (1 << (shift - 1))) >> shift).min(max);
                    *d = (sample as u16).to_le_bytes();
                });
        });
    Ok(image)
}

unsafe extern "C" fn collect(
    _ctx: *mut lh::heif_context,
    data: *const c_void,
    size: usize,
    userdata: *mut c_void,
) -> lh::heif_error {
    let out = unsafe { &mut *userdata.cast::<Vec<u8>>() };
    out.extend_from_slice(unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) });
    lh::heif_error {
        code: lh::heif_error_code_heif_error_Ok,
        subcode: lh::heif_suberror_code_heif_suberror_Unspecified,
        message: c"".as_ptr(),
    }
}

pub(super) fn encode_heif_pq(
    pq: &[u16],
    width: u32,
    height: u32,
    quality: u8,
    format: CompressionFormat,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    libheif();
    let nclx = pq_nclx()?;
    let image = pq_image(pq, width, height)?;
    let options = pq_options(&nclx)?;
    let mut failure = None;
    for descriptor in encoders(format) {
        match encode_with(descriptor, &image, &options, quality, exif) {
            Ok(bytes) => return Ok(bytes),
            Err(e) => failure = Some(e),
        }
    }
    let hint = heif_encoder_hint(format);
    Err(match failure {
        Some(e) => PipelineError::Encode(format!("{e}; {hint}")),
        None => PipelineError::Encode(hint.into()),
    })
}

fn encoders(format: CompressionFormat) -> Vec<*const lh::heif_encoder_descriptor> {
    let mut found = [ptr::null(); MAX_ENCODERS];
    let count = unsafe {
        lh::heif_get_encoder_descriptors(
            format as _,
            ptr::null(),
            found.as_mut_ptr(),
            MAX_ENCODERS as c_int,
        )
    };
    found[..usize::try_from(count).unwrap_or(0).min(MAX_ENCODERS)].to_vec()
}

fn encode_with(
    descriptor: *const lh::heif_encoder_descriptor,
    image: &Image,
    options: &Options,
    quality: u8,
    exif: Option<&ExifBlock>,
) -> crate::PipelineResult<Vec<u8>> {
    let ctx = Context(unsafe { lh::heif_context_alloc() });
    if ctx.0.is_null() {
        return Err(PipelineError::Encode("heif: context alloc failed".into()));
    }
    let mut raw = ptr::null_mut();
    check(
        unsafe { lh::heif_context_get_encoder(ctx.0, descriptor, &raw mut raw) },
        "encoder",
    )?;
    let encoder = Encoder(raw);
    check(
        unsafe { lh::heif_encoder_set_lossy_quality(encoder.0, c_int::from(quality)) },
        "quality",
    )?;
    let mut raw = ptr::null_mut();
    check(
        unsafe {
            lh::heif_context_encode_image(ctx.0, image.0, encoder.0, options.0, &raw mut raw)
        },
        "encode",
    )?;
    let handle = Handle(raw);
    if let Some(exif) = exif {
        let size = c_int::try_from(exif.tiff.len())
            .map_err(|_| PipelineError::Encode("heif exif: too large".into()))?;
        check(
            unsafe {
                lh::heif_context_add_exif_metadata(ctx.0, handle.0, exif.tiff.as_ptr().cast(), size)
            },
            "exif",
        )?;
    }
    let mut out = Vec::new();
    let mut writer = lh::heif_writer {
        writer_api_version: WRITER_API_VERSION,
        write: Some(collect),
    };
    check(
        unsafe { lh::heif_context_write(ctx.0, &raw mut writer, (&raw mut out).cast()) },
        "write",
    )?;
    Ok(out)
}
